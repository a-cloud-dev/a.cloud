import type { DOMOutputSpec } from "prosemirror-model";
import type { RichContext } from "../blocks/context";
import { tNow } from "@/i18n";
import styles from "../blocks.module.css";
import { LANGUAGES, languageOf } from "./languages";

export function languagePicker(
  raw: string,
  context: Pick<RichContext, "readOnly">,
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
      "aria-label": tNow("rt.code.plain"),
    },
    option("", tNow("rt.code.plain")),
    ...LANGUAGES.map((value) => option(value, value)),
  ];
}
