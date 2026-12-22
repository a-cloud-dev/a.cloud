import { hljs, isLoaded, languageOf } from "./languages";

type TokenKind =
  | "keyword"
  | "string"
  | "number"
  | "comment"
  | "title"
  | "attr"
  | "type"
  | "meta";

export type Token = { from: number; to: number; kind: TokenKind };

const KINDS: readonly [RegExp, TokenKind][] = [
  [/comment|quote/, "comment"],
  [/keyword|literal|selector-tag|doctag|operator|deletion|addition/, "keyword"],
  [/string|regexp|symbol|template/, "string"],
  [/number|bullet/, "number"],
  [/title|function|section|name|selector-id|selector-class/, "title"],
  [/attr|property|variable|params/, "attr"],
  [/built_in|type|class|tag/, "type"],
  [/meta|link/, "meta"],
];

function kindOf(classes: string): TokenKind | null {
  const names = classes
    .split(/\s+/)
    .filter((name) => name.startsWith("hljs-"))
    .map((name) => name.slice(5))
    .join(" ");
  return KINDS.find(([pattern]) => pattern.test(names))?.[1] ?? null;
}

const ENTITIES: Record<string, string> = {
  "&amp;": "&",
  "&lt;": "<",
  "&gt;": ">",
  "&quot;": '"',
  "&#x27;": "'",
  "&#39;": "'",
};

export function tokensOf(html: string): Token[] {
  const found: Token[] = [];
  const open: { from: number; kind: TokenKind | null }[] = [];
  let at = 0;
  for (const part of html.split(/(<\/?span[^>]*>)/)) {
    if (part.startsWith("</span")) {
      const top = open.pop();
      if (top?.kind && top.from < at)
        found.push({ from: top.from, to: at, kind: top.kind });
    } else if (part.startsWith("<span")) {
      open.push({
        from: at,
        kind: kindOf(/class="([^"]*)"/.exec(part)?.[1] ?? ""),
      });
    } else {
      at += part.replace(
        /&(amp|lt|gt|quot|#x27|#39);/g,
        (entity) => ENTITIES[entity] ?? entity,
      ).length;
    }
  }
  return found.sort(
    (left, right) => left.from - right.from || right.to - left.to,
  );
}

export function highlight(code: string, raw: string): Token[] {
  const language = languageOf(raw);
  if (
    !language ||
    !isLoaded(language) ||
    code.length === 0 ||
    code.length > 60000
  )
    return [];
  return tokensOf(
    hljs.highlight(code, { language, ignoreIllegals: true }).value,
  );
}
