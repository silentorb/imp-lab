//! Host-side service registration and command → service dispatch.

use crate::config::{ComponentConfig, ComponentKind, ExtensionConfig, ExtensionsConfig};
use serde_json::Value;
use std::collections::BTreeMap;
use std::ffi::{c_char, c_int, c_void, CStr};
use std::os::raw::c_uchar;
use thiserror::Error;

/// C ABI vtable for a long-lived Lab host service (playback-shaped in v1).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ImpLabServiceV0 {
    /// Opaque service context.
    pub ctx: *mut c_void,
    /// Start playback / primary action with graph JSON + optional neighbor path. The neighbor
    /// path is the open project's config file (`imp-project.json`, null with no project);
    /// referenced records are read from the data stores it configures.
    pub start: Option<
        unsafe extern "C" fn(
            ctx: *mut c_void,
            graph_json: *const c_uchar,
            graph_len: usize,
            neighbor_path: *const c_char,
            err_out: *mut c_char,
            err_len: usize,
        ) -> c_int,
    >,
    /// Stop / cancel.
    pub stop: Option<
        unsafe extern "C" fn(
            ctx: *mut c_void,
            err_out: *mut c_char,
            err_len: usize,
        ) -> c_int,
    >,
    /// Toggle start/stop.
    pub toggle: Option<
        unsafe extern "C" fn(
            ctx: *mut c_void,
            graph_json: *const c_uchar,
            graph_len: usize,
            neighbor_path: *const c_char,
            err_out: *mut c_char,
            err_len: usize,
        ) -> c_int,
    >,
    /// Returns 1 when active, 0 when idle, negative on error.
    pub is_playing: Option<unsafe extern "C" fn(ctx: *mut c_void) -> c_int>,
    /// Current playback position in seconds (0 when idle). Optional; older services may omit.
    pub position_secs: Option<unsafe extern "C" fn(ctx: *mut c_void) -> f64>,
    /// Deliver a service-defined event (UTF-8 JSON the host does not interpret), such as a
    /// playback service's live note on / off. Returns 0 on success. Optional.
    pub event: Option<
        unsafe extern "C" fn(
            ctx: *mut c_void,
            json: *const c_uchar,
            len: usize,
            err_out: *mut c_char,
            err_len: usize,
        ) -> c_int,
    >,
    /// Answer a service-defined request (UTF-8 JSON in, UTF-8 JSON reply out; the host does
    /// not interpret either). The reply is written to `out` (capacity `out_cap`) and its length
    /// to `out_len`. Returns 0 on success, [`SERVICE_REPLY_TOO_SMALL`] with `out_len` set to the
    /// needed size when `out` is too small, or another non-zero code with `err_out` on failure.
    /// Optional.
    pub request: Option<
        unsafe extern "C" fn(
            ctx: *mut c_void,
            json: *const c_uchar,
            len: usize,
            out: *mut c_uchar,
            out_cap: usize,
            out_len: *mut usize,
            err_out: *mut c_char,
            err_len: usize,
        ) -> c_int,
    >,
}

/// `request` return code: the reply buffer is too small; `out_len` holds the needed size.
pub const SERVICE_REPLY_TOO_SMALL: c_int = 2;
const INITIAL_REPLY_CAPACITY: usize = 16 * 1024;

// Safety: service vtables are process-lifetime function pointers + opaque ctx owned by the extension.
unsafe impl Send for ImpLabServiceV0 {}
unsafe impl Sync for ImpLabServiceV0 {}

/// One registered service keyed by implementation id.
#[derive(Clone, Copy)]
pub struct RegisteredService {
    /// Implementation id from `register_service` / service component.
    pub implementation_id: &'static str,
    /// Service vtable.
    pub vtable: ImpLabServiceV0,
}

/// In-memory map of registered services (implementation id → vtable).
#[derive(Default)]
pub struct ServiceRegistry {
    services: BTreeMap<String, ImpLabServiceV0>,
}

impl ServiceRegistry {
    /// Insert or replace a service by implementation id.
    pub fn insert(&mut self, implementation_id: impl Into<String>, vtable: ImpLabServiceV0) {
        self.services.insert(implementation_id.into(), vtable);
    }

    /// Look up a registered service.
    pub fn get(&self, implementation_id: &str) -> Option<&ImpLabServiceV0> {
        self.services.get(implementation_id)
    }

    /// Number of registered services.
    pub fn len(&self) -> usize {
        self.services.len()
    }

    /// Whether any services are registered.
    pub fn is_empty(&self) -> bool {
        self.services.is_empty()
    }

    /// Consume into the underlying map.
    pub fn into_map(self) -> BTreeMap<String, ImpLabServiceV0> {
        self.services
    }
}

/// Resolved command → service action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedCommandAction {
    /// Service component id from command params (`serviceId`).
    pub service_component_id: String,
    /// Service implementation id used to look up the registered vtable.
    pub service_implementation_id: String,
    /// Action name: `start` | `stop` | `toggle` | `is_playing` | `position`.
    pub action: String,
}

/// Menu item contribution derived from a `menu-item` component.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuItemContribution {
    /// Command id to emit (`implementationId`).
    pub command_id: String,
    /// Display label.
    pub label: String,
    /// Submenu title (`params.menu`).
    pub menu: String,
    /// Sort order within the submenu (`params.order`, default 0).
    pub order: i64,
    /// Editor component whose view menu bar shows the item (`params.view`). `None` puts it in
    /// the native menu.
    pub view: Option<String>,
}

/// Failures resolving or invoking an extension command.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CommandDispatchError {
    /// No enabled `command` component with this id.
    #[error("unknown or disabled command `{0}`")]
    UnknownCommand(String),
    /// Command params missing `serviceId` / `action`.
    #[error("command `{command}` missing params.{field}")]
    MissingParam {
        /// Command id.
        command: String,
        /// Param field name.
        field: &'static str,
    },
    /// No enabled `service` component for `serviceId`.
    #[error("unknown or disabled service component `{0}`")]
    UnknownServiceComponent(String),
    /// Service was not registered by any loaded cdylib.
    #[error("service `{0}` is not registered")]
    ServiceNotRegistered(String),
    /// Unsupported action name.
    #[error("unsupported service action `{0}`")]
    UnsupportedAction(String),
    /// Service returned a non-zero code (optional message).
    #[error("{0}")]
    ServiceFailed(String),
}

/// Collect enabled menu-item contributions, sorted by menu title then order.
pub fn menu_contributions_from_config(config: &ExtensionsConfig) -> Vec<MenuItemContribution> {
    let mut items: Vec<MenuItemContribution> = config
        .components
        .iter()
        .filter(|c| c.enabled && matches!(c.kind, ComponentKind::MenuItem))
        .filter_map(|c| {
            let ext = config.extensions.iter().find(|e| e.id == c.extension_id);
            if let Some(e) = ext {
                if !e.enabled {
                    return None;
                }
            }
            let params = c.merged_params(ext);
            let menu = params
                .get("menu")
                .and_then(|v| v.as_str())
                .unwrap_or("Extensions")
                .to_string();
            let order = params.get("order").and_then(|v| v.as_i64()).unwrap_or(0);
            let view = params
                .get("view")
                .and_then(|v| v.as_str())
                .map(str::to_string);
            let label = c
                .label
                .clone()
                .unwrap_or_else(|| c.implementation_id.clone());
            Some(MenuItemContribution {
                command_id: c.implementation_id.clone(),
                label,
                menu,
                order,
                view,
            })
        })
        .collect();
    items.sort_by(|a, b| {
        a.menu
            .cmp(&b.menu)
            .then(a.order.cmp(&b.order))
            .then(a.command_id.cmp(&b.command_id))
    });
    items
}

/// Resolve a command id to a service action using enabled components.
pub fn resolve_command_action(
    config: &ExtensionsConfig,
    command_id: &str,
) -> Result<ResolvedCommandAction, CommandDispatchError> {
    let command = config
        .components
        .iter()
        .find(|c| {
            c.enabled
                && matches!(c.kind, ComponentKind::Command)
                && (c.id == command_id || c.implementation_id == command_id)
        })
        .ok_or_else(|| CommandDispatchError::UnknownCommand(command_id.to_string()))?;

    let ext = config
        .extensions
        .iter()
        .find(|e| e.id == command.extension_id);
    if let Some(e) = ext {
        if !e.enabled {
            return Err(CommandDispatchError::UnknownCommand(command_id.to_string()));
        }
    }

    let params = command.merged_params(ext);
    let service_component_id = param_string(&params, "serviceId").ok_or_else(|| {
        CommandDispatchError::MissingParam {
            command: command_id.to_string(),
            field: "serviceId",
        }
    })?;
    let action = param_string(&params, "action").ok_or_else(|| {
        CommandDispatchError::MissingParam {
            command: command_id.to_string(),
            field: "action",
        }
    })?;

    let service = config
        .components
        .iter()
        .find(|c| {
            c.enabled
                && matches!(c.kind, ComponentKind::Service)
                && c.id == service_component_id
        })
        .ok_or_else(|| {
            CommandDispatchError::UnknownServiceComponent(service_component_id.clone())
        })?;

    Ok(ResolvedCommandAction {
        service_component_id,
        service_implementation_id: service.implementation_id.clone(),
        action,
    })
}

fn param_string(params: &BTreeMap<String, Value>, key: &str) -> Option<String> {
    params.get(key).and_then(|v| v.as_str()).map(str::to_string)
}

/// Invoke a resolved action on a registered service.
///
/// # Safety
///
/// `vtable` and its `ctx` must remain valid for the duration of the call (process-lifetime
/// extension registration).
pub unsafe fn invoke_service_action(
    vtable: &ImpLabServiceV0,
    action: &str,
    graph_json: Option<&str>,
    neighbor_path: Option<&str>,
) -> Result<Option<bool>, CommandDispatchError> {
    let mut err_buf = vec![0u8; 1024];
    let neighbor_c = neighbor_path
        .map(std::ffi::CString::new)
        .transpose()
        .map_err(|_| CommandDispatchError::ServiceFailed("invalid neighbor path".into()))?;
    let neighbor_ptr = neighbor_c
        .as_ref()
        .map(|c| c.as_ptr())
        .unwrap_or(std::ptr::null());
    let (graph_ptr, graph_len) = match graph_json {
        Some(s) => (s.as_ptr(), s.len()),
        None => (std::ptr::null(), 0),
    };

    match action {
        "start" => {
            let Some(start) = vtable.start else {
                return Err(CommandDispatchError::UnsupportedAction(action.into()));
            };
            let code = start(
                vtable.ctx,
                graph_ptr,
                graph_len,
                neighbor_ptr,
                err_buf.as_mut_ptr() as *mut c_char,
                err_buf.len(),
            );
            if code != 0 {
                return Err(CommandDispatchError::ServiceFailed(read_err(&err_buf, code)));
            }
            Ok(None)
        }
        "stop" => {
            let Some(stop) = vtable.stop else {
                return Err(CommandDispatchError::UnsupportedAction(action.into()));
            };
            let code = stop(
                vtable.ctx,
                err_buf.as_mut_ptr() as *mut c_char,
                err_buf.len(),
            );
            if code != 0 {
                return Err(CommandDispatchError::ServiceFailed(read_err(&err_buf, code)));
            }
            Ok(None)
        }
        "toggle" => {
            let Some(toggle) = vtable.toggle else {
                return Err(CommandDispatchError::UnsupportedAction(action.into()));
            };
            let code = toggle(
                vtable.ctx,
                graph_ptr,
                graph_len,
                neighbor_ptr,
                err_buf.as_mut_ptr() as *mut c_char,
                err_buf.len(),
            );
            if code != 0 {
                return Err(CommandDispatchError::ServiceFailed(read_err(&err_buf, code)));
            }
            Ok(None)
        }
        "is_playing" => {
            let Some(is_playing) = vtable.is_playing else {
                return Err(CommandDispatchError::UnsupportedAction(action.into()));
            };
            let code = is_playing(vtable.ctx);
            if code < 0 {
                return Err(CommandDispatchError::ServiceFailed(format!(
                    "is_playing failed ({code})"
                )));
            }
            Ok(Some(code != 0))
        }
        "position" => {
            // Position is exposed via `service_position_secs`; this action is reserved.
            Err(CommandDispatchError::UnsupportedAction(action.into()))
        }
        other => Err(CommandDispatchError::UnsupportedAction(other.into())),
    }
}

/// Read playback position in seconds from a service that publishes `position_secs`.
///
/// # Safety
///
/// `vtable` and its `ctx` must remain valid for the duration of the call.
pub unsafe fn service_position_secs(vtable: &ImpLabServiceV0) -> Result<f64, CommandDispatchError> {
    let Some(position_secs) = vtable.position_secs else {
        return Err(CommandDispatchError::UnsupportedAction("position".into()));
    };
    Ok(position_secs(vtable.ctx))
}

/// Deliver a service-defined JSON event to a service that publishes `event`.
///
/// # Safety
///
/// `vtable` and its `ctx` must remain valid for the duration of the call.
pub unsafe fn send_service_event(
    vtable: &ImpLabServiceV0,
    json: &str,
) -> Result<(), CommandDispatchError> {
    let Some(event) = vtable.event else {
        return Err(CommandDispatchError::UnsupportedAction("event".into()));
    };
    let mut err_buf = vec![0u8; 1024];
    let code = event(
        vtable.ctx,
        json.as_ptr(),
        json.len(),
        err_buf.as_mut_ptr() as *mut c_char,
        err_buf.len(),
    );
    if code != 0 {
        return Err(CommandDispatchError::ServiceFailed(read_err(&err_buf, code)));
    }
    Ok(())
}

/// Send a service-defined JSON request and return the service's JSON reply.
///
/// # Safety
///
/// `vtable` and its `ctx` must remain valid for the duration of the call.
pub unsafe fn send_service_request(
    vtable: &ImpLabServiceV0,
    json: &str,
) -> Result<String, CommandDispatchError> {
    let Some(request) = vtable.request else {
        return Err(CommandDispatchError::UnsupportedAction("request".into()));
    };
    let mut capacity = INITIAL_REPLY_CAPACITY;
    // One retry at the size the service asked for.
    for _ in 0..2 {
        let mut out = vec![0u8; capacity];
        let mut out_len = 0usize;
        let mut err_buf = vec![0u8; 1024];
        let code = request(
            vtable.ctx,
            json.as_ptr(),
            json.len(),
            out.as_mut_ptr(),
            out.len(),
            &mut out_len,
            err_buf.as_mut_ptr() as *mut c_char,
            err_buf.len(),
        );
        match code {
            0 => {
                out.truncate(out_len.min(out.len()));
                return String::from_utf8(out).map_err(|_| {
                    CommandDispatchError::ServiceFailed("reply is not UTF-8".into())
                });
            }
            SERVICE_REPLY_TOO_SMALL if out_len > capacity => capacity = out_len,
            _ => return Err(CommandDispatchError::ServiceFailed(read_err(&err_buf, code))),
        }
    }
    Err(CommandDispatchError::ServiceFailed(
        "reply kept growing past the requested size".into(),
    ))
}

/// Extension-side helper for `request`: write `reply` into the host's buffer.
///
/// Returns 0, or [`SERVICE_REPLY_TOO_SMALL`] with `out_len` set to the needed size.
///
/// # Safety
///
/// `out` must point to `out_cap` writable bytes (or be null with `out_cap == 0`), and `out_len`
/// must be null or writable.
pub unsafe fn write_service_reply(
    out: *mut c_uchar,
    out_cap: usize,
    out_len: *mut usize,
    reply: &str,
) -> c_int {
    let bytes = reply.as_bytes();
    if !out_len.is_null() {
        *out_len = bytes.len();
    }
    if bytes.len() > out_cap || (out.is_null() && !bytes.is_empty()) {
        return SERVICE_REPLY_TOO_SMALL;
    }
    std::ptr::copy_nonoverlapping(bytes.as_ptr(), out, bytes.len());
    0
}

fn read_err(buf: &[u8], code: c_int) -> String {
    let nul = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    if nul == 0 {
        return format!("service failed ({code})");
    }
    match std::str::from_utf8(&buf[..nul]) {
        Ok(s) if !s.is_empty() => s.to_string(),
        _ => format!("service failed ({code})"),
    }
}

/// Write a UTF-8 error message into a C out buffer (NUL-terminated when possible).
///
/// # Safety
///
/// `err_out` must be null or point to a writable buffer of at least `err_len` bytes.
pub unsafe fn write_service_error(err_out: *mut c_char, err_len: usize, message: &str) {
    if err_out.is_null() || err_len == 0 {
        return;
    }
    let bytes = message.as_bytes();
    let copy_len = bytes.len().min(err_len.saturating_sub(1));
    std::ptr::copy_nonoverlapping(bytes.as_ptr(), err_out as *mut u8, copy_len);
    *err_out.add(copy_len) = 0;
}

/// Helper used by host `register_service` to read a C string implementation id.
pub(crate) unsafe fn cstr_to_string(ptr: *const c_char) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    CStr::from_ptr(ptr).to_str().ok().map(str::to_string)
}

/// Re-export component types used when wiring params in docs/tests.
pub type _ComponentConfig = ComponentConfig;
pub type _ExtensionConfig = ExtensionConfig;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::parse_extensions_json;

    fn sample_config() -> ExtensionsConfig {
        parse_extensions_json(
            r#"{
              "version": 1,
              "extensions": [
                {"id":"aura-playback","enabled":true,"libraryPath":"extensions/aura_imp_lab_playback"}
              ],
              "components": [
                {
                  "id":"aura-playback",
                  "extensionId":"aura-playback",
                  "kind":"service",
                  "implementationId":"playback",
                  "enabled":true
                },
                {
                  "id":"play.start",
                  "extensionId":"aura-playback",
                  "kind":"command",
                  "implementationId":"play.start",
                  "enabled":true,
                  "params":{"serviceId":"aura-playback","action":"start"}
                },
                {
                  "id":"play.stop",
                  "extensionId":"aura-playback",
                  "kind":"command",
                  "implementationId":"play.stop",
                  "enabled":true,
                  "params":{"serviceId":"aura-playback","action":"stop"}
                },
                {
                  "id":"menu.play.start",
                  "extensionId":"aura-playback",
                  "kind":"menu-item",
                  "implementationId":"play.start",
                  "label":"Start",
                  "enabled":true,
                  "params":{"menu":"Play","order":10}
                },
                {
                  "id":"menu.play.stop",
                  "extensionId":"aura-playback",
                  "kind":"menu-item",
                  "implementationId":"play.stop",
                  "label":"Stop",
                  "enabled":true,
                  "params":{"menu":"Play","order":20}
                }
              ]
            }"#,
        )
        .expect("parse")
    }

    #[test]
    fn resolves_play_start_to_playback_service() {
        let config = sample_config();
        let resolved = resolve_command_action(&config, "play.start").expect("resolve");
        assert_eq!(resolved.service_component_id, "aura-playback");
        assert_eq!(resolved.service_implementation_id, "playback");
        assert_eq!(resolved.action, "start");
    }

    #[test]
    fn menu_items_grouped_and_ordered() {
        let items = menu_contributions_from_config(&sample_config());
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].menu, "Play");
        assert_eq!(items[0].command_id, "play.start");
        assert_eq!(items[0].order, 10);
        assert_eq!(items[1].command_id, "play.stop");
        assert_eq!(items[1].order, 20);
        assert!(items.iter().all(|item| item.view.is_none()));
    }

    #[test]
    fn menu_item_view_param_names_the_editor() {
        let config = parse_extensions_json(
            r#"{
              "version": 1,
              "extensions": [{"id":"ui","enabled":true,"uiLibraryPath":"ui.js"}],
              "components": [
                {"id":"menu.x","extensionId":"ui","kind":"menu-item","implementationId":"x.run",
                 "label":"Run","enabled":true,"params":{"menu":"Process","view":"x.editor"}}
              ]
            }"#,
        )
        .expect("parse");
        let items = menu_contributions_from_config(&config);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].view.as_deref(), Some("x.editor"));
        assert_eq!(items[0].menu, "Process");
    }

    unsafe extern "C" fn echo_event(
        _ctx: *mut c_void,
        json: *const c_uchar,
        len: usize,
        err_out: *mut c_char,
        err_len: usize,
    ) -> c_int {
        let text = std::str::from_utf8(std::slice::from_raw_parts(json, len)).unwrap();
        if text == "ok" {
            return 0;
        }
        write_service_error(err_out, err_len, &format!("rejected {text}"));
        -1
    }

    fn vtable_with_event(event: bool) -> ImpLabServiceV0 {
        type EventFn =
            unsafe extern "C" fn(*mut c_void, *const c_uchar, usize, *mut c_char, usize) -> c_int;
        ImpLabServiceV0 {
            ctx: std::ptr::null_mut(),
            start: None,
            stop: None,
            toggle: None,
            is_playing: None,
            position_secs: None,
            event: event.then_some(echo_event as EventFn),
            request: None,
        }
    }

    /// Replies `"<len>:" + "x" * len` for request text `len`, or an error for `"fail"`.
    unsafe extern "C" fn sized_request(
        _ctx: *mut c_void,
        json: *const c_uchar,
        len: usize,
        out: *mut c_uchar,
        out_cap: usize,
        out_len: *mut usize,
        err_out: *mut c_char,
        err_len: usize,
    ) -> c_int {
        let text = std::str::from_utf8(std::slice::from_raw_parts(json, len)).unwrap();
        if text == "fail" {
            write_service_error(err_out, err_len, "request failed");
            return -1;
        }
        let size: usize = text.parse().unwrap();
        write_service_reply(out, out_cap, out_len, &"x".repeat(size))
    }

    fn vtable_with_request(request: bool) -> ImpLabServiceV0 {
        type RequestFn = unsafe extern "C" fn(
            *mut c_void,
            *const c_uchar,
            usize,
            *mut c_uchar,
            usize,
            *mut usize,
            *mut c_char,
            usize,
        ) -> c_int;
        ImpLabServiceV0 {
            request: request.then_some(sized_request as RequestFn),
            ..vtable_with_event(false)
        }
    }

    #[test]
    fn requests_return_replies_growing_the_buffer_once() {
        let vtable = vtable_with_request(true);
        unsafe {
            assert_eq!(send_service_request(&vtable, "3"), Ok("xxx".into()));
            let big = INITIAL_REPLY_CAPACITY * 3;
            assert_eq!(send_service_request(&vtable, &big.to_string()).unwrap().len(), big);
            assert_eq!(
                send_service_request(&vtable, "fail"),
                Err(CommandDispatchError::ServiceFailed("request failed".into()))
            );
            assert_eq!(
                send_service_request(&vtable_with_request(false), "1"),
                Err(CommandDispatchError::UnsupportedAction("request".into()))
            );
        }
    }

    #[test]
    fn events_reach_the_service_and_report_its_errors() {
        let vtable = vtable_with_event(true);
        unsafe {
            assert_eq!(send_service_event(&vtable, "ok"), Ok(()));
            assert_eq!(
                send_service_event(&vtable, "nope"),
                Err(CommandDispatchError::ServiceFailed("rejected nope".into()))
            );
            assert_eq!(
                send_service_event(&vtable_with_event(false), "ok"),
                Err(CommandDispatchError::UnsupportedAction("event".into()))
            );
        }
    }

    #[test]
    fn missing_service_param_errors() {
        let config = parse_extensions_json(
            r#"{
              "version":1,
              "extensions":[{"id":"x","enabled":true}],
              "components":[{
                "id":"play.start","extensionId":"x","kind":"command",
                "implementationId":"play.start","enabled":true,"params":{"action":"start"}
              }]
            }"#,
        )
        .unwrap();
        let err = resolve_command_action(&config, "play.start").unwrap_err();
        assert!(matches!(
            err,
            CommandDispatchError::MissingParam { field: "serviceId", .. }
        ));
    }
}
