import type { DOMOutputSpec, NodeSpec } from "prosemirror-model";
import { isActiveHref } from "@/href";
import type { RichContext } from "./context";
import { dueText, extensionOf, isOverdue } from "./embeds";
import styles from "../blocks.module.css";

function text(value: unknown): string {
  return typeof value === "string" ? value : "";
}

function card(
  href: string,
  kind: string,
  extra: Record<string, string>,
  parts: DOMOutputSpec[],
): DOMOutputSpec {
  return [
    "a",
    {
      class: styles.embed,
      ...(isActiveHref(href) ? { href } : {}),
      "data-embed": kind,
      contenteditable: "false",
      ...extra,
    },
    ...parts,
  ];
}

export function extraNodes(context: RichContext): Record<string, NodeSpec> {
  return {
    due: {
      group: "inline",
      inline: true,
      atom: true,
      selectable: true,
      attrs: { date: { default: "" } },
      parseDOM: [
        {
          tag: "span[data-due]",
          getAttrs: (dom) => ({ date: dom.getAttribute("data-due") ?? "" }),
        },
      ],
      toDOM: (node) => {
        const date = text(node.attrs.date);
        return [
          "span",
          {
            class: `${styles.due} ${isOverdue(date, new Date()) ? styles.due_overdue : ""}`,
            "data-due": date,
            contenteditable: "false",
          },
          dueText(date, context.lang),
        ];
      },
    },
    fileEmbed: {
      group: "block",
      atom: true,
      selectable: true,
      attrs: {
        id: { default: null },
        name: { default: "" },
        mime: { default: "" },
        href: { default: "" },
      },
      parseDOM: [
        {
          tag: "a[data-embed=file]",
          priority: 60,
          getAttrs: (dom) => ({
            name: dom.getAttribute("data-name") ?? "",
            mime: dom.getAttribute("data-mime") ?? "",
            href: dom.getAttribute("href") ?? "",
          }),
        },
      ],
      toDOM: (node) => {
        const name = text(node.attrs.name);
        const mime = text(node.attrs.mime);
        return card(
          text(node.attrs.href),
          "file",
          { "data-name": name, "data-mime": mime },
          [
            ["span", { class: styles.embedBadge }, extensionOf(name)],
            [
              "span",
              { class: styles.embedBody },
              ["span", { class: styles.embedTitle }, name],
              ["span", { class: styles.embedMeta }, mime],
            ],
          ],
        );
      },
    },
    issueEmbed: {
      group: "block",
      atom: true,
      selectable: true,
      attrs: {
        id: { default: null },
        key: { default: "" },
        title: { default: "" },
        resolved: { default: false },
        href: { default: "" },
      },
      parseDOM: [
        {
          tag: "a[data-embed=issue]",
          priority: 60,
          getAttrs: (dom) => ({
            key: dom.getAttribute("data-key") ?? "",
            title: dom.getAttribute("data-title") ?? "",
            resolved: dom.getAttribute("data-resolved") === "true",
            href: dom.getAttribute("href") ?? "",
          }),
        },
      ],
      toDOM: (node) =>
        card(
          text(node.attrs.href),
          "issue",
          {
            "data-key": text(node.attrs.key),
            "data-title": text(node.attrs.title),
            "data-resolved": String(node.attrs.resolved === true),
          },
          [
            [
              "span",
              {
                class: `${styles.embedDot} ${node.attrs.resolved === true ? styles.embedDone : ""}`,
              },
            ],
            ["span", { class: styles.embedKey }, text(node.attrs.key)],
            ["span", { class: styles.embedTitle }, text(node.attrs.title)],
          ],
        ),
    },
  };
}
