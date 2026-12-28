import { execFileSync } from "node:child_process";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const { chromium } = await import(process.env.PLAYWRIGHT_MODULE ?? "playwright");
const gallery = process.env.GALLERY ?? "http://127.0.0.1:4041";
const to = fileURLToPath(new URL("../site/pictures/kit/", import.meta.url));
const WIDE = 880;
const CASES = { rows: 720, form: 720, "guide-access": 560, "guide-comments": 720, "guide-files": 720, "guide-board": WIDE,
  "guide-chart": WIDE, "guide-timeline": WIDE, "guide-graph": WIDE, "guide-properties": 560, "guide-table": WIDE, "guide-text": 720 };
const chosen = process.argv.slice(2);

const folder = await mkdtemp(join(tmpdir(), "site-pictures-"));
const browser = await chromium.launch({ executablePath: process.env.E2E_CHROMIUM });
for (const [name, width] of Object.entries(CASES)) {
  if (chosen.length > 0 && !chosen.includes(name)) continue;
  for (const theme of ["light", "dark"]) {
    const page = await browser.newPage({ viewport: { width, height: 560 }, deviceScaleFactor: 2, colorScheme: theme, reducedMotion: "reduce", timezoneId: "UTC" });
    await page.clock.setFixedTime(new Date("2027-01-05T11:00:00Z"));
    await page.goto(`${gallery}/elements.html?case=${name}&theme=${theme}`, { waitUntil: "networkidle" });
    const shot = join(folder, "shot.png");
    await page.locator("main").first().screenshot({ path: shot });
    const file = `${name.replace("guide-", "")}${theme === "dark" ? "-dark" : ""}.webp`;
    execFileSync("cwebp", ["-quiet", "-q", "84", shot, "-o", join(to, file)]);
    await page.close();
  }
}
await browser.close();
await rm(folder, { recursive: true });
