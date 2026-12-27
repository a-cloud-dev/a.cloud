import assert from "node:assert/strict";
import { readFile, stat } from "node:fs/promises";
import { createServer } from "node:http";
import { extname, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";

const { chromium } = await import(process.env.PLAYWRIGHT_MODULE ?? "playwright");
const AxeBuilder = process.env.AXE_MODULE ? (await import(process.env.AXE_MODULE)).default : null;
const site = fileURLToPath(new URL("../site", import.meta.url));
const mime = { ".html": "text/html", ".css": "text/css", ".js": "text/javascript", ".json": "application/json",
  ".svg": "image/svg+xml", ".mp4": "video/mp4", ".webm": "video/webm", ".webp": "image/webp", ".png": "image/png", ".woff2": "font/woff2" };
const server = createServer(async (req, res) => {
  const request = new URL(req.url, "http://localhost");
  if (!request.pathname.startsWith("/a.cloud/")) return res.writeHead(404).end();
  let path = resolve(site, "." + decodeURIComponent(request.pathname.slice("/a.cloud".length)));
  if (path !== site && !path.startsWith(site + sep)) return res.writeHead(404).end();
  try {
    if ((await stat(path)).isDirectory()) {
      if (!request.pathname.endsWith("/")) return res.writeHead(301, { location: request.pathname + "/" + request.search }).end();
      path = resolve(path, "index.html");
    }
    res.writeHead(200, { "content-type": mime[extname(path)] ?? "application/octet-stream" }).end(await readFile(path));
  } catch {
    res.writeHead(404).end();
  }
});
await new Promise(resolve => server.listen(0, "127.0.0.1", resolve));
const base = `http://127.0.0.1:${server.address().port}/a.cloud/`;
let browser;
try {
  browser = await chromium.launch({ executablePath: process.env.E2E_CHROMIUM, args: process.env.E2E_LOW_MEMORY ? ["--single-process", "--no-zygote", "--disable-gpu"] : [] });
  for (const colorScheme of ["light", "dark"]) {
    for (const width of [320, 375, 768, 1440]) {
      const context = await browser.newContext({ viewport: { width, height: 900 }, colorScheme });
      const page = await context.newPage();
      const errors = [];
      page.on("pageerror", error => errors.push(String(error)));
      page.on("response", response => {
        if (response.status() >= 400) errors.push(`${response.status()} ${response.url()}`);
      });
      await page.goto(base);
      const tabs = await page.getByRole("tab").all();
      assert.equal(tabs.length, 8);
      for (const tab of tabs) {
        await tab.click();
        await page.waitForFunction(() => {
          const shot = document.querySelector("#shot");
          return shot.complete && shot.naturalWidth > 0;
        });
      }
      await tabs.at(-1).press("ArrowRight");
      assert.equal(await tabs[0].getAttribute("aria-selected"), "true", "the arrow keys go round the apps");
      await page.getByRole("switch", { name: "Calendar" }).click();
      assert.equal(await page.locator("#state").textContent(), "Off");
      assert.equal(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth), 0, `the page fits ${width} pixels`);
      for (const link of await page.locator("a[href^='#']").all()) {
        assert.equal(await page.locator(await link.getAttribute("href")).count(), 1);
      }
      if (AxeBuilder) {
        const result = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"]).analyze();
        assert.deepEqual(result.violations.map(({ id, nodes }) => ({ id, targets: nodes.map(node => node.target) })), [], `${colorScheme} ${width}`);
      }
      assert.deepEqual(errors, []);
      await context.close();
    }
  }
} finally {
  await browser?.close();
  server.close();
}
