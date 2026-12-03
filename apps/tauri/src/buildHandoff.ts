/**
 * Build handoff (webview side): when a newer build is published to this build's channel, Lab
 * snapshots the open documents, starts the new build with them and exits; the new build restores
 * them. See `docs/features/build-handoff.md`.
 */

import type { Graph } from "imp-core-types";
import type { EditorDocument } from "./documents";

/** Event the host emits once per newer build id. */
export const BUILD_AVAILABLE_EVENT = "lab://build-available";

export type BuildAvailablePayload = { id: string };

/** One open tab, as handed to the next build. */
export type HandoffDoc = {
  nodeType: string;
  title: string;
  /** Saved record's node id; `null` for a record that was never saved. */
  nodeId: string | null;
  /** Unsaved changes (always true for a never-saved record). */
  dirty: boolean;
  /** Imp graph tabs: the current graph, when dirty or unsaved. */
  graph?: Graph;
  /** Extension editor tabs: the current value in stored form (the editor's `serialize`). */
  stored?: unknown;
};

export type HandoffSnapshot = {
  version: 1;
  projectPath: string | null;
  /** Index of the active tab in `docs` (-1 for none). */
  activeIndex: number;
  docs: HandoffDoc[];
};

/**
 * The snapshot of the open tabs. Saved tabs without changes carry only their node id (the next
 * build reopens them from their store); dirty and never-saved tabs carry their content.
 */
export function snapshotFromDocuments(
  docs: readonly EditorDocument[],
  activeId: string | null,
  projectPath: string | null,
  serialize: (doc: EditorDocument) => unknown,
): HandoffSnapshot {
  return {
    version: 1,
    projectPath,
    activeIndex: docs.findIndex((d) => d.id === activeId),
    docs: docs.map((doc) => {
      const nodeId = doc.record?.nodeId ?? null;
      const dirty = doc.dirty || nodeId === null;
      const entry: HandoffDoc = { nodeType: doc.nodeType, title: doc.title, nodeId, dirty };
      if (dirty) {
        if (doc.graph !== undefined) entry.graph = doc.graph;
        else entry.stored = serialize(doc);
      }
      return entry;
    }),
  };
}

/** A snapshot from JSON; `null` when it isn't a supported one. */
export function parseHandoff(text: string): HandoffSnapshot | null {
  let value: unknown;
  try {
    value = JSON.parse(text);
  } catch {
    return null;
  }
  if (!value || typeof value !== "object") return null;
  const snap = value as Partial<HandoffSnapshot>;
  if (snap.version !== 1 || !Array.isArray(snap.docs)) return null;
  const docs = snap.docs.filter(
    (d): d is HandoffDoc =>
      !!d &&
      typeof d.nodeType === "string" &&
      typeof d.title === "string" &&
      (d.nodeId === null || typeof d.nodeId === "string") &&
      typeof d.dirty === "boolean",
  );
  return {
    version: 1,
    projectPath: typeof snap.projectPath === "string" ? snap.projectPath : null,
    activeIndex: typeof snap.activeIndex === "number" ? snap.activeIndex : -1,
    docs,
  };
}

/** Whether focus is in a text field (typing there must not be cut off). */
export function isTextEditingTarget(el: Element | null): boolean {
  if (!el || !(el instanceof HTMLElement)) {
    return false;
  }
  if (el.isContentEditable) {
    return true;
  }
  const tag = el.tagName;
  return tag === "INPUT" || tag === "TEXTAREA";
}

/** Lab switches builds only when idle: nothing playing and no text field focused. */
export function readyToHandOff(state: { playing: boolean; typing: boolean }): boolean {
  return !state.playing && !state.typing;
}
