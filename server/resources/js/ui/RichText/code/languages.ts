import hljs from "highlight.js/lib/core";

export const LANGUAGES = [
  "javascript",
  "typescript",
  "json",
  "python",
  "bash",
  "sql",
  "xml",
  "css",
  "yaml",
  "rust",
  "java",
  "go",
  "markdown",
  "diff",
] as const;

export type Language = (typeof LANGUAGES)[number];

const ALIASES: Record<string, Language> = {
  js: "javascript",
  jsx: "javascript",
  mjs: "javascript",
  ts: "typescript",
  tsx: "typescript",
  py: "python",
  sh: "bash",
  shell: "bash",
  zsh: "bash",
  html: "xml",
  htm: "xml",
  svg: "xml",
  yml: "yaml",
  rs: "rust",
  golang: "go",
  md: "markdown",
  patch: "diff",
};

export function languageOf(raw: string): Language | null {
  const name = raw.trim().toLowerCase();
  const found = ALIASES[name] ?? name;
  return LANGUAGES.find((language) => language === found) ?? null;
}

const LOADERS: Record<
  Language,
  () => Promise<{ default: Parameters<typeof hljs.registerLanguage>[1] }>
> = {
  javascript: () => import("highlight.js/lib/languages/javascript"),
  typescript: () => import("highlight.js/lib/languages/typescript"),
  json: () => import("highlight.js/lib/languages/json"),
  python: () => import("highlight.js/lib/languages/python"),
  bash: () => import("highlight.js/lib/languages/bash"),
  sql: () => import("highlight.js/lib/languages/sql"),
  xml: () => import("highlight.js/lib/languages/xml"),
  css: () => import("highlight.js/lib/languages/css"),
  yaml: () => import("highlight.js/lib/languages/yaml"),
  rust: () => import("highlight.js/lib/languages/rust"),
  java: () => import("highlight.js/lib/languages/java"),
  go: () => import("highlight.js/lib/languages/go"),
  markdown: () => import("highlight.js/lib/languages/markdown"),
  diff: () => import("highlight.js/lib/languages/diff"),
};

export function isLoaded(language: Language): boolean {
  return hljs.getLanguage(language) !== undefined;
}

export async function loadLanguage(language: Language): Promise<void> {
  if (isLoaded(language)) return;
  const module = await LOADERS[language]();
  hljs.registerLanguage(language, module.default);
}

export { hljs };
