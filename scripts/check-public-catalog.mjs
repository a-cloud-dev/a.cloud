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
  const context = await browser.newContext({ viewport: { width: 1440, height: 1000 } });
  const page = await context.newPage();
  const errors = [];
  page.on("pageerror", error => errors.push(String(error)));
  page.on("response", response => {
    if (response.url().startsWith(base) && response.status() >= 400) errors.push(`${response.status()} ${response.url()}`);
  });
  const checkAccessibility = async (label, selector) => {
    if (!AxeBuilder) return;
    const result = await new AxeBuilder({ page })
      .include(selector)
      .withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"])
      .analyze();
    assert.deepEqual(result.violations.map(({ id, nodes }) => ({ id, targets: nodes.map(node => node.target) })), [], label);
  };
  const waitResults = (result) => page.waitForFunction(text => document.querySelector("#result-count")?.textContent === text, result);
  await page.goto(base, { waitUntil: "domcontentloaded" });
  await checkAccessibility("Landing navigation accessibility", "header");
  await page.getByRole("navigation", { name: "Main" }).getByText("App Store").click();
  await page.waitForURL(base + "catalog/");
  await page.getByRole("heading", { name: "App Store", exact: true }).waitFor();
  const snapshot = JSON.parse(await readFile(resolve(site, "catalog/data.json")));
  await waitResults(`${snapshot.extensions.length} extensions`);
  assert.equal(await page.locator("#catalog-grid li").count(), snapshot.extensions.length);
  await checkAccessibility("Catalog filters and cards accessibility", "main");
  for (const entry of snapshot.extensions) {
    for (const media of [entry.icon, ...entry.screenshots, entry.video].filter(Boolean)) {
      const response = await page.request.head(base + "catalog/" + media);
      assert.equal(response.status(), 200, media + " missing at the deploy subpath");
    }
  }
  assert.ok(snapshot.extensions.every(entry => !("downloadUrl" in entry)), "public data must not expose an install action");
  assert.equal(await page.getByRole("button", { name: /^Install/ }).count(), 0);

  const search = page.getByRole("searchbox", { name: "Search extensions" });
  await search.fill("graphviz");
  await waitResults("1 extension");
  await page.getByRole("heading", { name: "Graphviz Diagrams" }).waitFor();
  await page.getByRole("button", { name: "Knowledge" }).click();
  await page.getByText("No extensions match.", { exact: false }).waitFor();
  await page.getByRole("button", { name: "All", exact: true }).click();
  await page.getByLabel("Description language").selectOption("de");
  assert.equal(await page.locator("#catalog-grid p").first().getAttribute("lang"), "de");
  await page.getByRole("link", { name: "View details for Graphviz Diagrams" }).click();
  await page.waitForURL(base + "catalog/?extension=diagrams");
  const modal = page.getByRole("dialog", { name: "Graphviz Diagrams" });
  await modal.getByRole("heading", { name: "Changelog" }).waitFor();
  await checkAccessibility("Extension details accessibility", "dialog");
  assert.ok((await modal.locator(".catalog-notes li").count()) > 0);
  const player = modal.locator("video");
  assert.equal(await player.count(), 1);
  await player.evaluate(element => new Promise((resolve, reject) => {
    element.addEventListener("loadedmetadata", resolve, { once: true });
    element.addEventListener("error", () => reject(new Error("Demo video could not load")), { once: true });
    element.preload = "metadata";
    element.load();
  }));
  assert.ok(await player.evaluate(element => Number.isFinite(element.duration) && element.duration > 0));
  assert.equal(await modal.getByRole("img").count(), 2);
  assert.ok((await modal.getByRole("link", { name: "Full changelog on GitHub ↗" }).getAttribute("href")).includes("/CHANGELOG.md"));
  await page.keyboard.press("Escape");
  await page.waitForURL(base + "catalog/");
  await modal.waitFor({ state: "hidden" });
  await search.fill("");
  await page.getByLabel("Description language").selectOption("en");
  if (process.env.CATALOG_SCREENSHOTS) {
    await page.locator("#showcase img").evaluate(img => img.decode());
    await page.screenshot({ path: process.env.CATALOG_SCREENSHOTS + "/catalog-desktop.png" });
  }

  await page.goto(base + "catalog/?extension=wiki", { waitUntil: "domcontentloaded" });
  await page.getByRole("dialog", { name: "Wiki" }).waitFor();
  await page.getByRole("button", { name: "Close", exact: false }).click();
  await page.waitForURL(base + "catalog/");
  await page.setViewportSize({ width: 320, height: 780 });
  await page.getByRole("region", { name: "All extensions" }).waitFor();
  assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), "mobile catalog overflow");
  if (process.env.CATALOG_SCREENSHOTS) {
    await page.screenshot({ path: process.env.CATALOG_SCREENSHOTS + "/catalog-mobile.png" });
  }
  await page.getByRole("link", { name: "How to install on your server" }).click();
  await page.waitForURL(base + "docs.html#extensions");
  await page.getByRole("heading", { name: "Extensions", exact: true }).waitFor();
  await checkAccessibility("Installation section accessibility", "#extensions");
  const mobileDocsWidth = await page.evaluate(() => document.documentElement.scrollWidth);
  assert.equal(mobileDocsWidth, 320, "previous docs page should not overflow");
  await page.goto(base, { waitUntil: "domcontentloaded" });
  await page.getByRole("region", { name: "Interactive example" }).waitFor();
  const mobileLandingWidth = await page.evaluate(() => document.documentElement.scrollWidth);
  assert.equal(mobileLandingWidth, 320, "previous landing should not overflow");
  assert.deepEqual(errors, []);
  console.log(`Pages catalog passed at real /a.cloud/ path (${snapshot.extensions.length} official extensions).`);
} finally {
  await browser?.close();
  await new Promise(resolve => server.close(resolve));
}
