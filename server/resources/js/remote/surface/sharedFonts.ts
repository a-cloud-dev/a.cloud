import { getBytes } from "@/http/bytes";
import {
  facesFor,
  fontList,
  parseFaces,
  type FontEntry,
  type FontFaceFile,
  type FontWanted,
} from "./fontFaces.ts";

export type FontPart = { unicodeRange: string; bytes: ArrayBuffer };

const stylesheets = import.meta.glob<string>(
  [
    "/node_modules/@fontsource-variable/*/{index,wght-italic}.css",
    "/node_modules/@fontsource/*/{400,400-italic,700,700-italic}.css",
  ],
  { eager: true, query: "?raw", import: "default" },
);

const files = import.meta.glob<string>(
  [
    "/node_modules/@fontsource-variable/*/files/*-wght-{normal,italic}.woff2",
    "/node_modules/@fontsource/*/files/*-{400,700}-{normal,italic}.woff2",
  ],
  { eager: true, query: "?url&no-inline", import: "default" },
);

const licences = import.meta.glob<string>(
  [
    "/node_modules/@fontsource-variable/*/LICENSE",
    "/node_modules/@fontsource/*/LICENSE",
  ],
  { eager: true, query: "?raw", import: "default" },
);

function licenceName(text: string): string {
  if (/open font license/i.test(text)) return "OFL-1.1";
  if (/apache license/i.test(text)) return "Apache-2.0";
  return /ubuntu font licen[cs]e/i.test(text) ? "UFL-1.0" : "";
}

const folderOf = (path: string): string => path.slice(0, path.lastIndexOf("/"));

export const FACES: readonly FontFaceFile[] = Object.entries(
  stylesheets,
).flatMap(([path, css]) =>
  parseFaces(
    css,
    folderOf(path),
    licenceName(licences[`${folderOf(path)}/LICENSE`] ?? ""),
  ),
);

export const LICENCES: Readonly<Record<string, string>> = licences;

export const addressOf = (face: FontFaceFile): string | undefined =>
  files[face.path];

export const sharedFontList = (): FontEntry[] => fontList(FACES);

export async function sharedFont(
  wanted: FontWanted,
): Promise<FontPart[] | null> {
  const found = facesFor(FACES, wanted);
  if (found.length === 0) return null;
  return Promise.all(
    found.map(async (face) => {
      const address = addressOf(face);
      if (address === undefined)
        throw new Error(`the font file of ${face.family} is missing`);
      return {
        unicodeRange: face.unicodeRange,
        bytes: new Uint8Array(await getBytes(address)).buffer,
      };
    }),
  );
}
