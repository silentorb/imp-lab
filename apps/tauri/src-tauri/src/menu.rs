//! Native application menu bar (File / Edit / View + extension contributions).
//!
//! Kept thin: `menu-item` components with a `view` param go in that editor's view menu bar
//! instead.
//!
//! Clicks emit `editor://command` for the React shell to handle.
//! Accelerators are derived from the host bindings table (VS Code–style).

use crate::bindings::{self, Bindings};
use crate::extensions;
use imp_lab_extensions::menu_contributions_from_config;
use std::collections::BTreeMap;
use tauri::menu::{Menu, MenuBuilder, MenuItem, MenuItemBuilder, SubmenuBuilder};
use tauri::{AppHandle, Runtime};

const CMD_PROJECT_NEW: &str = "project.new";
const CMD_PROJECT_OPEN: &str = "project.open";
const CMD_PROJECT_MANAGE_STORES: &str = "project.manage-stores";
const CMD_DOCUMENT_NEW_GRAPH: &str = "document.new.graph";
const CMD_DOCUMENT_SAVE: &str = "document.save";
const CMD_DOCUMENT_DUPLICATE: &str = "document.duplicate-to-store";
const CMD_DOCUMENT_CLOSE_ACTIVE: &str = "document.close_active";
const CMD_EDIT_UNDO: &str = "edit.undo";
const CMD_EDIT_REDO: &str = "edit.redo";
const CMD_VIEW_TOGGLE_COLOR_SCHEME: &str = "view.toggle-color-scheme";
const CMD_SETTINGS_OPEN: &str = "settings.open";
const CMD_RECORDS_SEARCH: &str = "records.search";
/// No default binding: the graph view opens its picker on Shift+A itself, and a native
/// Shift+A accelerator would swallow capital A in text fields.
const CMD_GRAPH_ADD_NODE: &str = "graph.add-node";

/// Builds the global File / Edit / View menu bar, plus extension submenus.
pub fn build<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    let runtime = extensions::ensure_loaded();
    let bindings = bindings::ensure_loaded(&runtime.result.contributions.command_ids);

    let new_project = item(app, CMD_PROJECT_NEW, "New Project…", bindings)?;
    let open_project = item(app, CMD_PROJECT_OPEN, "Open Project…", bindings)?;
    let manage_stores = item(
        app,
        CMD_PROJECT_MANAGE_STORES,
        "Manage Data Stores…",
        bindings,
    )?;
    let new_graph = item(app, CMD_DOCUMENT_NEW_GRAPH, "New graph", bindings)?;
    // One New item per extension editor (`node-type-editor` components).
    let new_records = extensions::editors()
        .iter()
        .map(|editor| {
            item(
                app,
                &extensions::new_record_command(&editor.id),
                &format!("New {}", editor.label.to_lowercase()),
                bindings,
            )
        })
        .collect::<tauri::Result<Vec<_>>>()?;
    // File → Import, one item per `record-importer` component.
    let importers = extensions::importers();
    let import = if importers.is_empty() {
        None
    } else {
        let mut sub = SubmenuBuilder::new(app, "Import");
        for importer in &importers {
            sub = sub.item(&item(
                app,
                &extensions::import_record_command(&importer.id),
                &importer.label,
                bindings,
            )?);
        }
        Some(sub.build()?)
    };
    let save = item(app, CMD_DOCUMENT_SAVE, "Save", bindings)?;
    let duplicate = item(app, CMD_DOCUMENT_DUPLICATE, "Duplicate to Store…", bindings)?;
    let close = item(app, CMD_DOCUMENT_CLOSE_ACTIVE, "Close", bindings)?;
    let mut file = SubmenuBuilder::new(app, "File")
        .item(&new_project)
        .item(&open_project)
        .item(&manage_stores)
        .separator()
        .item(&new_graph);
    for new_record in &new_records {
        file = file.item(new_record);
    }
    if let Some(import) = &import {
        file = file.item(import);
    }
    let file = file
        .item(&save)
        .item(&duplicate)
        .item(&close)
        .build()?;

    let undo = item(app, CMD_EDIT_UNDO, "Undo", bindings)?;
    let redo = item(app, CMD_EDIT_REDO, "Redo", bindings)?;
    let add_node = item(app, CMD_GRAPH_ADD_NODE, "Add Node…", bindings)?;
    let settings = item(app, CMD_SETTINGS_OPEN, "Settings…", bindings)?;
    let edit = SubmenuBuilder::new(app, "Edit")
        .item(&undo)
        .item(&redo)
        .separator()
        .item(&add_node)
        .separator()
        .item(&settings)
        .build()?;

    let toggle_theme = item(
        app,
        CMD_VIEW_TOGGLE_COLOR_SCHEME,
        "Toggle light/dark",
        bindings,
    )?;
    let go_to_record = item(app, CMD_RECORDS_SEARCH, "Go to Record…", bindings)?;
    let view = SubmenuBuilder::new(app, "View")
        .item(&go_to_record)
        .separator()
        .item(&toggle_theme)
        .build()?;

    let mut builder = MenuBuilder::new(app).item(&file).item(&edit).item(&view);

    if let Some(config) = runtime.config.as_ref() {
        let items = menu_contributions_from_config(config);
        let mut by_menu: BTreeMap<&str, Vec<_>> = BTreeMap::new();
        // Items with a `view` belong to that editor's view menu bar (drawn in the webview).
        for contrib in items.iter().filter(|c| c.view.is_none()) {
            by_menu
                .entry(contrib.menu.as_str())
                .or_default()
                .push(contrib);
        }
        for (menu_title, menu_items) in by_menu {
            let mut sub = SubmenuBuilder::new(app, menu_title);
            for contrib in menu_items {
                let menu_item = item(app, &contrib.command_id, &contrib.label, bindings)?;
                sub = sub.item(&menu_item);
            }
            let submenu = sub.build()?;
            builder = builder.item(&submenu);
        }
    }

    builder.build()
}

fn item<R: Runtime>(
    app: &AppHandle<R>,
    id: &str,
    label: &str,
    bindings: &Bindings,
) -> tauri::Result<MenuItem<R>> {
    let mut builder = MenuItemBuilder::with_id(id, label);
    if let Some(accel) = bindings.accelerator_for_command(id) {
        builder = builder.accelerator(accel);
    }
    builder.build(app)
}
