//! UI components implemented in an extension's webview UI library, and default key bindings.
//!
//! A `node-type-editor` component wires one implementation from its extension's UI library
//! (`uiLibraryPath`) to records of one Tome node type. Which node type it edits, the record
//! column it reads and writes, and the services it talks to are configuration; the library only
//! exports implementations by id. A `record-importer` component imports a picked file as a new
//! record of one editor's node type, through a dialog its UI library implements. A `binding`
//! component adds a default key binding.

use crate::config::{ComponentKind, ExtensionsConfig};
use crate::settings::{enabled_components, param_str, service_implementation};
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;

/// Column type used when a `node-type-editor` doesn't name one.
pub const DEFAULT_COLUMN_TYPE: &str = "json";

/// An enabled `node-type-editor` component.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeTypeEditorDecl {
    /// Component id.
    pub id: String,
    /// Owning extension; its UI library holds the implementation.
    pub extension_id: String,
    /// Implementation id exported by the UI library.
    pub implementation_id: String,
    /// Singular label for one record ("Sketch"): New menu items, explorer badges.
    pub label: String,
    /// Tome type-table id; a record of this node type is a member of that table.
    pub node_type_id: String,
    /// Title of the type-table hub node ("Sketches") when Lab adds the type to a store.
    pub type_title: String,
    /// Node-stored column holding the record's value.
    pub column: String,
    /// Tome column type of `column`.
    pub column_type: String,
    /// `type` tag of standalone JSON documents of this node type (seeding sample projects).
    pub document_type: Option<String>,
    /// Merged params passed to the implementation. A `serviceId` naming a service component is
    /// replaced by that service's implementation id.
    pub params: BTreeMap<String, Value>,
}

/// A file-picker filter of a `record-importer`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileFilter {
    /// Filter label ("MIDI file").
    pub name: String,
    /// Extensions without the dot (`mid`).
    pub extensions: Vec<String>,
}

/// An enabled `record-importer` component.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordImporterDecl {
    /// Component id.
    pub id: String,
    /// Owning extension; its UI library holds the import dialog implementation.
    pub extension_id: String,
    /// Implementation id exported by the UI library.
    pub implementation_id: String,
    /// Menu text under File → Import ("MIDI file…").
    pub label: String,
    /// The `node-type-editor` component whose node type the imported record has.
    pub editor: String,
    /// File-picker filters; empty means any file.
    pub filters: Vec<FileFilter>,
    /// Merged params passed to the implementation. A `serviceId` naming a service component is
    /// replaced by that service's implementation id.
    pub params: BTreeMap<String, Value>,
}

/// An enabled `binding` component.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BindingDecl {
    pub id: String,
    pub command: String,
    pub key: String,
    pub modifiers: Vec<String>,
}

/// The enabled `node-type-editor` components, plus problems found while reading them.
pub fn node_type_editors(config: &ExtensionsConfig) -> (Vec<NodeTypeEditorDecl>, Vec<String>) {
    let mut editors: Vec<NodeTypeEditorDecl> = Vec::new();
    let mut warnings = Vec::new();
    for (component, mut params) in enabled_components(config, ComponentKind::NodeTypeEditor) {
        let has_ui_library = config
            .extensions
            .iter()
            .any(|e| e.id == component.extension_id && e.ui_library_path.is_some());
        if !has_ui_library {
            warnings.push(format!(
                "node-type-editor `{}`: extension `{}` has no uiLibraryPath",
                component.id, component.extension_id
            ));
            continue;
        }
        if component.implementation_id.is_empty() {
            warnings.push(format!(
                "node-type-editor `{}` needs an implementationId",
                component.id
            ));
            continue;
        }
        let (Some(node_type_id), Some(column)) =
            (param_str(&params, "nodeTypeId"), param_str(&params, "column"))
        else {
            warnings.push(format!(
                "node-type-editor `{}` needs nodeTypeId and column",
                component.id
            ));
            continue;
        };
        if editors.iter().any(|e| e.node_type_id == node_type_id) {
            warnings.push(format!(
                "node-type-editor `{}`: node type `{node_type_id}` already has an editor",
                component.id
            ));
            continue;
        }
        if let Some(service) = param_str(&params, "serviceId") {
            match service_implementation(config, &service) {
                Some(implementation) => {
                    params.insert("serviceId".into(), Value::String(implementation));
                }
                None => {
                    warnings.push(format!(
                        "node-type-editor `{}` names service `{service}`, which is not an enabled service",
                        component.id
                    ));
                    params.remove("serviceId");
                }
            }
        }
        let label = component
            .label
            .clone()
            .unwrap_or_else(|| component.id.clone());
        editors.push(NodeTypeEditorDecl {
            id: component.id.clone(),
            extension_id: component.extension_id.clone(),
            implementation_id: component.implementation_id.clone(),
            type_title: param_str(&params, "typeTitle").unwrap_or_else(|| label.clone()),
            label,
            node_type_id,
            column,
            column_type: param_str(&params, "columnType")
                .unwrap_or_else(|| DEFAULT_COLUMN_TYPE.into()),
            document_type: param_str(&params, "documentType"),
            params,
        });
    }
    (editors, warnings)
}

fn file_filters(value: Option<&Value>) -> Option<Vec<FileFilter>> {
    let Some(value) = value else {
        return Some(Vec::new());
    };
    value
        .as_array()?
        .iter()
        .map(|filter| {
            let name = filter.get("name")?.as_str()?.to_string();
            let extensions = filter
                .get("extensions")?
                .as_array()?
                .iter()
                .map(|e| e.as_str().map(|e| e.trim_start_matches('.').to_string()))
                .collect::<Option<Vec<_>>>()?;
            Some(FileFilter { name, extensions })
        })
        .collect()
}

/// The enabled `record-importer` components, plus problems found while reading them. An
/// importer must name an enabled, valid `node-type-editor` (`params.editor`).
pub fn record_importers(config: &ExtensionsConfig) -> (Vec<RecordImporterDecl>, Vec<String>) {
    let (editors, _) = node_type_editors(config);
    let mut importers = Vec::new();
    let mut warnings = Vec::new();
    for (component, mut params) in enabled_components(config, ComponentKind::RecordImporter) {
        let has_ui_library = config
            .extensions
            .iter()
            .any(|e| e.id == component.extension_id && e.ui_library_path.is_some());
        if !has_ui_library {
            warnings.push(format!(
                "record-importer `{}`: extension `{}` has no uiLibraryPath",
                component.id, component.extension_id
            ));
            continue;
        }
        if component.implementation_id.is_empty() {
            warnings.push(format!(
                "record-importer `{}` needs an implementationId",
                component.id
            ));
            continue;
        }
        let Some(editor) = param_str(&params, "editor") else {
            warnings.push(format!(
                "record-importer `{}` needs an editor",
                component.id
            ));
            continue;
        };
        if !editors.iter().any(|e| e.id == editor) {
            warnings.push(format!(
                "record-importer `{}` names editor `{editor}`, which is not an enabled node-type-editor",
                component.id
            ));
            continue;
        }
        let Some(filters) = file_filters(params.get("filters")) else {
            warnings.push(format!(
                "record-importer `{}`: filters must be [{{name, extensions}}]",
                component.id
            ));
            continue;
        };
        if let Some(service) = param_str(&params, "serviceId") {
            match service_implementation(config, &service) {
                Some(implementation) => {
                    params.insert("serviceId".into(), Value::String(implementation));
                }
                None => {
                    warnings.push(format!(
                        "record-importer `{}` names service `{service}`, which is not an enabled service",
                        component.id
                    ));
                    params.remove("serviceId");
                }
            }
        }
        importers.push(RecordImporterDecl {
            id: component.id.clone(),
            extension_id: component.extension_id.clone(),
            implementation_id: component.implementation_id.clone(),
            label: component
                .label
                .clone()
                .unwrap_or_else(|| component.id.clone()),
            editor,
            filters,
            params,
        });
    }
    (importers, warnings)
}

/// The enabled `binding` components, plus problems found while reading them.
pub fn binding_decls(config: &ExtensionsConfig) -> (Vec<BindingDecl>, Vec<String>) {
    let mut bindings = Vec::new();
    let mut warnings = Vec::new();
    for (component, params) in enabled_components(config, ComponentKind::Binding) {
        let (Some(command), Some(key)) = (param_str(&params, "command"), param_str(&params, "key"))
        else {
            warnings.push(format!("binding `{}` needs command and key", component.id));
            continue;
        };
        let modifiers = params
            .get("modifiers")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
            .unwrap_or_default();
        bindings.push(BindingDecl {
            id: component.id.clone(),
            command,
            key,
            modifiers,
        });
    }
    (bindings, warnings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::parse_extensions_json;

    fn config() -> ExtensionsConfig {
        parse_extensions_json(
            r#"{
              "version": 1,
              "extensions": [
                {"id":"svc","libraryPath":"extensions/svc"},
                {"id":"ui","uiLibraryPath":"extensions/ui/index.js"},
                {"id":"no-ui"}
              ],
              "components": [
                {"id":"playback","extensionId":"svc","kind":"service","implementationId":"play"},
                {"id":"sketch-editor","extensionId":"ui","kind":"node-type-editor",
                 "implementationId":"sketch","label":"Sketch",
                 "params":{"nodeTypeId":"01SKETCH","column":"sketch","typeTitle":"Sketches",
                           "documentType":"sketch","serviceId":"playback"}},
                {"id":"twice","extensionId":"ui","kind":"node-type-editor","implementationId":"sketch",
                 "params":{"nodeTypeId":"01SKETCH","column":"sketch"}},
                {"id":"headless","extensionId":"no-ui","kind":"node-type-editor","implementationId":"x",
                 "params":{"nodeTypeId":"01OTHER","column":"x"}},
                {"id":"missing","extensionId":"ui","kind":"node-type-editor","implementationId":"x"},
                {"id":"off","extensionId":"ui","kind":"node-type-editor","implementationId":"x",
                 "enabled":false,"params":{"nodeTypeId":"01OFF","column":"x"}},
                {"id":"midi","extensionId":"ui","kind":"record-importer","implementationId":"import",
                 "label":"MIDI file…",
                 "params":{"editor":"sketch-editor","serviceId":"playback",
                           "filters":[{"name":"MIDI file","extensions":["mid",".midi"]}]}},
                {"id":"no-editor","extensionId":"ui","kind":"record-importer","implementationId":"import",
                 "params":{"editor":"off"}},
                {"id":"bad-filters","extensionId":"ui","kind":"record-importer","implementationId":"import",
                 "params":{"editor":"sketch-editor","filters":[{"name":"x"}]}},
                {"id":"headless-import","extensionId":"no-ui","kind":"record-importer",
                 "implementationId":"import","params":{"editor":"sketch-editor"}},
                {"id":"draw","extensionId":"ui","kind":"binding",
                 "params":{"command":"sketch.draw","key":"d"}},
                {"id":"new","extensionId":"ui","kind":"binding",
                 "params":{"command":"document.new:sketch-editor","key":"n","modifiers":["ctrl"]}},
                {"id":"bad","extensionId":"ui","kind":"binding","params":{"key":"x"}}
              ]
            }"#,
        )
        .unwrap()
    }

    #[test]
    fn reads_node_type_editors_resolving_services() {
        let (editors, warnings) = node_type_editors(&config());
        assert_eq!(editors.len(), 1, "{warnings:?}");
        let editor = &editors[0];
        assert_eq!(editor.implementation_id, "sketch");
        assert_eq!(editor.node_type_id, "01SKETCH");
        assert_eq!(editor.type_title, "Sketches");
        assert_eq!(editor.column_type, DEFAULT_COLUMN_TYPE);
        assert_eq!(editor.document_type.as_deref(), Some("sketch"));
        assert_eq!(editor.params["serviceId"], Value::String("play".into()));
        assert_eq!(warnings.len(), 3, "{warnings:?}");
        assert!(warnings.iter().any(|w| w.contains("already has an editor")));
        assert!(warnings.iter().any(|w| w.contains("no uiLibraryPath")));
        assert!(warnings.iter().any(|w| w.contains("needs nodeTypeId")));
    }

    #[test]
    fn reads_record_importers() {
        let (importers, warnings) = record_importers(&config());
        assert_eq!(importers.len(), 1, "{warnings:?}");
        let importer = &importers[0];
        assert_eq!(importer.implementation_id, "import");
        assert_eq!(importer.label, "MIDI file…");
        assert_eq!(importer.editor, "sketch-editor");
        assert_eq!(
            importer.filters,
            vec![FileFilter {
                name: "MIDI file".into(),
                extensions: vec!["mid".into(), "midi".into()],
            }]
        );
        assert_eq!(importer.params["serviceId"], Value::String("play".into()));
        assert_eq!(warnings.len(), 3, "{warnings:?}");
        assert!(warnings.iter().any(|w| w.contains("not an enabled node-type-editor")));
        assert!(warnings.iter().any(|w| w.contains("filters must be")));
        assert!(warnings.iter().any(|w| w.contains("no uiLibraryPath")));
    }

    #[test]
    fn reads_bindings() {
        let (bindings, warnings) = binding_decls(&config());
        assert_eq!(
            bindings.iter().map(|b| b.command.as_str()).collect::<Vec<_>>(),
            vec!["sketch.draw", "document.new:sketch-editor"]
        );
        assert_eq!(bindings[1].modifiers, vec!["ctrl".to_string()]);
        assert_eq!(warnings.len(), 1);
    }
}
