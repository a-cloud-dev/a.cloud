import { describe, expect, test } from "vitest";
import {
  dueText,
  extensionOf,
  isOverdue,
} from "./embeds";

describe("embeds", () => {
  test("reads extensions", () => {
    expect(extensionOf("plan.final.pdf")).toBe("PDF");
    expect(extensionOf("README")).toBe("FILE");
  });

  test("formats due dates and flags overdue ones", () => {
    expect(dueText("2026-12-24", "en")).toContain("2026");
    expect(dueText("bad", "en")).toBe("bad");
    expect(isOverdue("2026-12-01", new Date(2026, 11, 16))).toBe(true);
    expect(isOverdue("2026-12-16", new Date(2026, 11, 16))).toBe(false);
  });
});
