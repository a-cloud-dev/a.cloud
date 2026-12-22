import type { Node as PmNode } from "prosemirror-model";
import {
  Plugin,
  PluginKey,
  TextSelection,
  type EditorState,
  type Transaction,
} from "prosemirror-state";
import { Decoration, DecorationSet, type EditorView } from "prosemirror-view";
import styles from "../blocks.module.css";
import { isLoaded, languageOf, loadLanguage } from "./languages";
import { highlight } from "./tokens";

const REFRESH = "codeHighlight";

function decorate(
  doc: PmNode,
  request: (language: string) => void,
): DecorationSet {
  const marks: Decoration[] = [];
  doc.descendants((node, pos) => {
    if (node.type.name !== "codeBlock") return true;
    const raw = String(node.attrs.language ?? "");
    const language = languageOf(raw);
    if (language && !isLoaded(language)) request(language);
    for (const token of highlight(node.textContent, raw))
      marks.push(
        Decoration.inline(pos + 1 + token.from, pos + 1 + token.to, {
          class: styles[`tok_${token.kind}`] ?? "",
        }),
      );
    return false;
  });
  return DecorationSet.create(doc, marks);
}

function exitAfter(state: EditorState, trim: boolean): Transaction | null {
  const { $from } = state.selection;
  const paragraph = state.schema.nodes.paragraph;
  if (!paragraph) return null;
  const after = $from.after();
  const tr = state.tr;
  if (trim) tr.delete($from.pos - 1, $from.pos);
  const end = tr.mapping.map(after);
  tr.insert(end, paragraph.create());
  return tr
    .setSelection(TextSelection.near(tr.doc.resolve(end + 1)))
    .scrollIntoView();
}

function codeEnter(
  state: EditorState,
  shortcut: boolean,
): Transaction | null {
  const { $from, empty } = state.selection;
  if (!empty || $from.parent.type.name !== "codeBlock") return null;
  const atEnd = $from.parentOffset === $from.parent.content.size;
  if (shortcut) return exitAfter(state, false);
  if (atEnd && $from.parent.textContent.endsWith("\n"))
    return exitAfter(state, true);
  return state.tr.insertText("\n").scrollIntoView();
}

export function codeHighlight(getView: () => EditorView | null): Plugin {
  const pending = new Set<string>();
  const request = (language: string) => {
    const known = languageOf(language);
    if (!known || pending.has(known)) return;
    pending.add(known);
    void loadLanguage(known).then(() => {
      const view = getView();
      if (view)
        view.dispatch(
          view.state.tr.setMeta(REFRESH, true).setMeta("addToHistory", false),
        );
    });
  };
  return new Plugin({
    key: new PluginKey("codeHighlight"),
    props: {
      decorations: (state) => decorate(state.doc, request),
      handleDOMEvents: {
        change: (view, event) => {
          const target = event.target;
          if (
            !(target instanceof HTMLSelectElement) ||
            target.dataset.codeLanguage === undefined
          )
            return false;
          const $pos = view.state.doc.resolve(view.posAtDOM(target, 0));
          const block = $pos.parent;
          if (block.type.name !== "codeBlock") return false;
          view.dispatch(
            view.state.tr
              .setNodeMarkup($pos.before(), undefined, {
                ...block.attrs,
                language: target.value,
              })
              .setMeta("addToHistory", false),
          );
          return true;
        },
      },
      handleKeyDown: (view, event) => {
        if (event.key !== "Enter" || event.shiftKey || event.isComposing)
          return false;
        const tr = codeEnter(view.state, event.metaKey || event.ctrlKey);
        if (!tr) return false;
        view.dispatch(tr);
        return true;
      },
    },
  });
}
