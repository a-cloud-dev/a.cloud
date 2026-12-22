import type { DOMOutputSpec } from "prosemirror-model";
import type { RichContext } from "../blocks/context";
import styles from "../blocks.module.css";
import { LANGUAGES, languageOf } from "./languages";

export function languagePicker(
  raw: string,
  context: Pick<RichContext, "plainCode" | "readOnly">,
): DOMOutputSpec {
  const current = languageOf(raw) ?? "";
  if (context.readOnly)
    return [
      "span",
      { class: styles.codeLanguage, contenteditable: "false" },
      current,
    ];
  const option = (value: string, label: string): DOMOutputSpec => [
    "option",
    value === current ? { value, selected: "selected" } : { value },
    label,
  ];
  return [
    "select",
    {
      class: styles.codeLanguage,
      contenteditable: "false",
      "data-code-language": "",
      "aria-label": context.plainCode,
    },
    option("", context.plainCode),
    ...LANGUAGES.map((value) => option(value, value)),
  ];
}
