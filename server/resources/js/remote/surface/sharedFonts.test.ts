import { describe, expect, it } from "vitest";
import { facesFor } from "./fontFaces.ts";
import { addressOf, FACES, LICENCES, sharedFontList } from "./sharedFonts.ts";

const families = () => [
  ...new Set(sharedFontList().map((entry) => entry.family)),
];

describe("the shared fonts", () => {
  it("has the families with the metrics of the usual office fonts", () => {
    expect(families()).toEqual(
      expect.arrayContaining([
        "Arimo",
        "Caladea",
        "Carlito",
        "Cousine",
        "Tinos",
        "Inter",
      ]),
    );
    expect(families()).toHaveLength(30);
  });

  it("holds only fonts under an open licence whose text ships with them", () => {
    expect(new Set(sharedFontList().map((entry) => entry.license))).toEqual(
      new Set(["OFL-1.1", "Apache-2.0"]),
    );
    expect(Object.keys(LICENCES)).toHaveLength(30);
  });

  it("has a file and a unicode range for every face", () => {
    expect(
      FACES.filter(
        (face) =>
          addressOf(face) === undefined || !face.unicodeRange.startsWith("U+"),
      ),
    ).toEqual([]);
  });

  it("takes only the parts of a face that write the text", () => {
    const wanted = { family: "Carlito", weight: 400, style: "normal" as const };
    const all = facesFor(FACES, { ...wanted, text: null });
    const cyrillic = facesFor(FACES, { ...wanted, text: "ж" });

    expect(all.length).toBeGreaterThan(cyrillic.length);
    expect(cyrillic.map((face) => face.path.split("/").at(-1))).toEqual([
      "carlito-cyrillic-400-normal.woff2",
    ]);
  });

  it("has no face for a family it does not ship", () => {
    const wanted = { weight: 400, style: "normal" as const, text: "a" };

    expect(facesFor(FACES, { ...wanted, family: "Ubuntu Sans" })).toEqual([]);
  });

  it("finds a variable face by a weight inside its range and nothing outside", () => {
    const wanted = { family: "Inter", style: "normal" as const, text: "a" };

    expect(facesFor(FACES, { ...wanted, weight: 550 })).toHaveLength(1);
    expect(facesFor(FACES, { ...wanted, weight: 950 })).toEqual([]);
    expect(
      facesFor(FACES, { ...wanted, family: "../Inter", weight: 400 }),
    ).toEqual([]);
  });
});
