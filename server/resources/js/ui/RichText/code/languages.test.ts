import { describe, expect, test } from "vitest";
import { languageOf, loadLanguage } from "./languages";
import { highlight, tokensOf } from "./tokens";

describe("code languages", () => {
  test("maps aliases and rejects unknown names", () => {
    expect(languageOf("TS")).toBe("typescript");
    expect(languageOf(" yml ")).toBe("yaml");
    expect(languageOf("cobol")).toBeNull();
    expect(languageOf("")).toBeNull();
  });

  test("reads token ranges from highlighted html with entities", () => {
    const tokens = tokensOf(
      '<span class="hljs-keyword">if</span> a &lt; <span class="hljs-string">&quot;x&quot;</span>',
    );
    expect(tokens).toEqual([
      { from: 0, to: 2, kind: "keyword" },
      { from: 7, to: 10, kind: "string" },
    ]);
  });

  test("highlights only loaded languages", async () => {
    expect(highlight("const a = 1", "javascript")).toEqual([]);
    await loadLanguage("javascript");
    const kinds = highlight("const a = 1 // note", "js").map(
      (token) => token.kind,
    );
    expect(kinds).toContain("keyword");
    expect(kinds).toContain("number");
    expect(kinds).toContain("comment");
  });
});
