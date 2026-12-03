import { describe, expect, test } from "bun:test";
import {
  parseHandoff,
  readyToHandOff,
  snapshotFromDocuments,
  type HandoffSnapshot,
} from "./buildHandoff";
import type { EditorDocument } from "./documents";

const record = (nodeId: string) => ({ nodeId, corpusId: "c", contentDir: "/c" });

const docs: EditorDocument[] = [
  { id: "a", title: "Clean", nodeType: "t", record: record("a"), dirty: false, value: { n: 1 } },
  { id: "b", title: "Edited", nodeType: "t", record: record("b"), dirty: true, value: { n: 2 } },
  { id: "tmp", title: "New", nodeType: "t", record: null, dirty: true, value: { n: 3 } },
  {
    id: "g",
    title: "Graph",
    nodeType: "graph",
    record: record("g"),
    dirty: true,
    graph: { nodes: {}, edges: {} },
  },
];

const serialize = (doc: EditorDocument) => ({ stored: doc.value });

describe("snapshotFromDocuments", () => {
  const snap = snapshotFromDocuments(docs, "tmp", "/p/imp-project.json", serialize);

  test("keeps tab order, the active tab and the project", () => {
    expect(snap.projectPath).toBe("/p/imp-project.json");
    expect(snap.activeIndex).toBe(2);
    expect(snap.docs.map((d) => d.title)).toEqual(["Clean", "Edited", "New", "Graph"]);
  });

  test("clean saved tabs carry only their node id", () => {
    expect(snap.docs[0]).toEqual({ nodeType: "t", title: "Clean", nodeId: "a", dirty: false });
  });

  test("dirty and unsaved tabs carry their content in stored form", () => {
    expect(snap.docs[1]).toMatchObject({ nodeId: "b", dirty: true, stored: { stored: { n: 2 } } });
    expect(snap.docs[2]).toMatchObject({ nodeId: null, dirty: true, stored: { stored: { n: 3 } } });
    expect(snap.docs[3]).toMatchObject({ nodeId: "g", graph: { nodes: {}, edges: {} } });
    expect(snap.docs[3]?.stored).toBeUndefined();
  });

  test("round-trips through JSON", () => {
    expect(parseHandoff(JSON.stringify(snap))).toEqual(snap);
  });
});

describe("parseHandoff", () => {
  test("rejects unsupported snapshots and drops malformed tabs", () => {
    expect(parseHandoff("nope")).toBeNull();
    expect(parseHandoff(JSON.stringify({ version: 2, docs: [] }))).toBeNull();
    const snap = parseHandoff(
      JSON.stringify({ version: 1, docs: [{ title: "x" }, { nodeType: "t", title: "y", nodeId: null, dirty: true }] }),
    ) as HandoffSnapshot;
    expect(snap.docs.map((d) => d.title)).toEqual(["y"]);
    expect(snap.projectPath).toBeNull();
    expect(snap.activeIndex).toBe(-1);
  });
});

describe("readyToHandOff", () => {
  test("waits while playing or typing", () => {
    expect(readyToHandOff({ playing: false, typing: false })).toBe(true);
    expect(readyToHandOff({ playing: true, typing: false })).toBe(false);
    expect(readyToHandOff({ playing: false, typing: true })).toBe(false);
  });
});
