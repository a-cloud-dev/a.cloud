export type FontStyle = "normal" | "italic";

export type FontFaceFile = {
  family: string;
  style: FontStyle;
  weight: string;
  unicodeRange: string;
  license: string;
  path: string;
};

export type FontEntry = Pick<
  FontFaceFile,
  "family" | "style" | "weight" | "license"
>;

export type FontWanted = {
  family: string;
  weight: number;
  style: FontStyle;
  text: string | null;
};

const BLOCK = /@font-face\s*{([^}]*)}/g;
const VARIABLE_SUFFIX = / Variable$/;

const declared = (block: string, property: string): string =>
  new RegExp(`${property}:\\s*([^;]+);`).exec(block)?.[1].trim() ?? "";

export function parseFaces(
  css: string,
  folder: string,
  license: string,
): FontFaceFile[] {
  return [...css.matchAll(BLOCK)].map(([, block]) => ({
    family: declared(block, "font-family")
      .replace(/^['"]|['"]$/g, "")
      .replace(VARIABLE_SUFFIX, ""),
    style: declared(block, "font-style") === "italic" ? "italic" : "normal",
    weight: declared(block, "font-weight"),
    unicodeRange: declared(block, "unicode-range"),
    license,
    path: `${folder}/${/url\(\.\/([^)]+\.woff2)\)/.exec(block)?.[1] ?? ""}`,
  }));
}

export function fontList(faces: readonly FontFaceFile[]): FontEntry[] {
  const entries = faces.map(
    ({ family, style, weight, license }) =>
      [
        `${family}|${style}|${weight}`,
        { family, style, weight, license },
      ] as const,
  );
  return [...new Map(entries).values()].sort(
    (a, b) =>
      a.family.localeCompare(b.family) ||
      a.weight.localeCompare(b.weight) ||
      a.style.localeCompare(b.style),
  );
}

function covers(weight: string, wanted: number): boolean {
  const [low, high = low] = weight.split(" ").map(Number);
  return wanted >= low && wanted <= high;
}

function ranges(unicodeRange: string): [number, number][] {
  return unicodeRange.split(",").map((part) => {
    const [low, high = low] = part.trim().slice(2).split("-");
    return [parseInt(low, 16), parseInt(high, 16)];
  });
}

function writes(unicodeRange: string, text: string): boolean {
  const spans = ranges(unicodeRange);
  return [...text].some((character) => {
    const code = character.codePointAt(0) ?? 0;
    return spans.some(([low, high]) => code >= low && code <= high);
  });
}

export function facesFor(
  faces: readonly FontFaceFile[],
  { family, weight, style, text }: FontWanted,
): FontFaceFile[] {
  return faces.filter(
    (face) =>
      face.family === family &&
      face.style === style &&
      covers(face.weight, weight) &&
      (text === null || writes(face.unicodeRange, text)),
  );
}
