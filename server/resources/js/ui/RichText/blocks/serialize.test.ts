import { EditorState, TextSelection } from "prosemirror-state";
import { describe, expect, test } from "vitest";
import { loadDocument } from "../model/load";
import { insertDue } from "./blocks";
import { richNodes } from "./nodes";

const model = {
  kind: "document",
  doc: {
    type: "doc",
    content: [
      {
        type: "paragraph",
        attrs: { id: "a" },
        content: [{ type: "text", text: "Ship " }],
      },
    ],
  },
  styles: [],
  defaults: { fontFamily: "", fontSize: 11, paragraph: {} },
  page: {
    width: 595,
    height: 842,
    margin: { top: 72, right: 72, bottom: 72, left: 72 },
    landscape: false,
  },
  headers: [],
  comments: [],
  media: [],
};

describe("rich nodes", () => {
  test("a due date inserts as an atom followed by a real space", () => {
    const loaded = loadDocument(
      JSON.parse(JSON.stringify(model)),
      (src) => src,
      richNodes({
        lang: "en",
        readOnly: false,
        tocTitle: "",
        childrenTitle: "",
        plainCode: "",
        children: () => [],
      }),
    );
    if (!loaded.ok) throw new Error("document did not load");
    let state = EditorState.create({
      doc: loaded.loaded.doc,
      selection: undefined,
    });
    state = state.apply(state.tr.setSelection(TextSelection.atEnd(state.doc)));
    insertDue("2026-12-24")(state, (tr) => {
      state = state.apply(tr);
    });
    expect(JSON.stringify(state.doc.toJSON())).not.toContain('"text":null');
    expect(JSON.stringify(state.doc.toJSON())).toContain('"date":"2026-12-24"');
  });
});
