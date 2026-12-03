# Build handoff

## Summary

A build of Imp Lab that runs from a **build channel** notices when a newer build is published there and switches the running app over to it: it hands its open tabs (with unsaved changes) to the new build, starts it, and exits. Rebuilding no longer needs the app closed, and work in progress survives.

It is a development convenience for exported builds (the workbench's Windows export uses it). Outside a build channel it does nothing.

## Build channel

```text
<root>/
  current.json              {"version": 1, "build": "<id>"}
  imp-lab.exe               the launcher (crates/imp_lab_launcher)
  builds/<id>/imp-lab.exe   one complete build: the app and its extensions pack
```

- Each build lives in its own folder, so publishing one never overwrites files a running build holds open (Windows locks a running exe and its loaded extension libraries). The app loads the pack beside its exe (`extensions.json` in the build folder), so a build folder is self-contained.
- `current.json` names the newest build. Publishers write the build folder completely, then replace `current.json` atomically.
- Build ids are plain folder names (no separators, not starting with `.`). The workbench uses UTC timestamps.
- The **launcher** (`imp_lab_launcher`, bin `imp-lab-launcher`, exported as `imp-lab.exe`) starts the build `current.json` names, passing its arguments through, and exits at once. On failure it writes `launcher-error.txt` beside itself.
- A running app is **in** a channel when its exe's folder sits in `builds/` and the folder above holds `current.json` (`channel_of_exe`). Any other layout (dev runs, a single-folder export) has no channel.

## Switching

1. The host polls `current.json` once a second (`builds.rs`). When it names a build other than the running one, it emits `lab://build-available` `{id}` to the webview, once per id.
2. The webview shows *New build ready (id) · switching when idle* and checks every second until Lab is idle: nothing playing (`get_playback_status`; no playback service counts as not playing) and no text field focused. Playback and recordings run on the transport, so a switch never cuts them off.
3. It sends a snapshot of the open tabs to `handoff_to_build`. The host writes it to `handoff.json` in the user config dir ([user state](user-state.md)), saves window geometry and flushes UI state, starts the new build with `--handoff <path>`, and exits.
4. At startup the new build calls `take_handoff` (reads the file named by `--handoff` and deletes it). A snapshot replaces the usual open-tabs restore. The status line reads *Switched to build id*.

## Snapshot

`{version: 1, projectPath, activeIndex, docs: [{nodeType, title, nodeId, dirty, graph?, stored?}]}`

| Tab | Carries | Restored as |
| --- | --- | --- |
| Saved, no changes | `nodeId` | Reopened from its store |
| Saved, unsaved changes | `nodeId` + content | Reopened, then the content applied as one undo step (still dirty) |
| Never saved | content | A new unsaved tab with the same title |

Content is the Imp graph (`graph`) or the extension editor's value in stored form (`stored`: the editor's `serialize`, read back with its `parse`, as when saving). A saved record that can no longer be opened comes back as an unsaved tab when it had changes, so they are never lost.

Not carried over: undo history (a restored tab starts a new history), selections, scroll and zoom, playhead positions, open dialogs. Window geometry and editor prefs persist through [user state](user-state.md) as usual.

## Runtime

- Rust: `crates/imp_lab_launcher` (channel parsing, launcher bin), `apps/tauri/src-tauri/src/builds.rs` (poller; commands `build_channel_info`, `handoff_to_build`, `take_handoff`)
- React: `apps/tauri/src/buildHandoff.ts` (snapshot, idle rule) and the restore/switch effects in `App.tsx`
