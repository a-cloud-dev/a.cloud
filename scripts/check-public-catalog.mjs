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
  const context = await browser.newContext({ viewport: { width: 1440, height: 1100 } });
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
  assert.equal(await page.locator("#catalog-grid li > [data-slot=card].store-card").count(), snapshot.extensions.length);
  const alignment = await page.evaluate(() => {
    const rect = selector => document.querySelector(selector).getBoundingClientRect();
    const card = rect(".store-card");
    return [
      Math.abs(rect("#categories").left - card.left),
      Math.abs(rect("#categories").top - rect(".catalog-search").top),
      Math.abs(rect(".store-card-actions").top - document.querySelectorAll(".store-card-actions")[1].getBoundingClientRect().top),
    ];
  });
  assert.ok(alignment.every(delta => delta <= 1), `desktop browse alignment: ${alignment}`);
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
  assert.equal(await page.locator("#catalog-grid .store-card-description").first().getAttribute("lang"), "de");
  await page.getByRole("link", { name: "View details for Graphviz Diagrams" }).click();
  await page.waitForURL(url => url.searchParams.get("extension") === "diagrams" && url.searchParams.get("lang") === "de");
  const detail = page.getByRole("article").filter({ has: page.getByRole("heading", { name: "Graphviz Diagrams", level: 1 }) });
  await detail.getByRole("heading", { name: "Changelog" }).waitFor();
  assert.equal(await page.evaluate(() => document.activeElement?.id), "extension-title");
  assert.equal(await detail.locator(".store-description").getAttribute("lang"), "de");
  await checkAccessibility("Extension details accessibility", "#extension-body");
  assert.ok((await detail.locator(".catalog-notes li").count()) > 0);
  assert.match(await detail.getByRole("link", { name: "Registry signature ↗" }).getAttribute("href"), /index\.json\.sig$/);
  assert.match(await detail.getByRole("link", { name: "Installation guide ↗" }).getAttribute("href"), /docs\.html#extensions$/);

  const gallery = detail.getByRole("region", { name: "Graphviz Diagrams gallery" });
  await gallery.focus();
  await page.keyboard.press("ArrowRight");
  await gallery.getByRole("img", { name: "Graphviz Diagrams · Screenshot 2" }).waitFor();
  assert.equal(await detail.getByRole("button", { name: "Screenshot 2" }).getAttribute("aria-pressed"), "true");
  assert.match(await detail.getByRole("link", { name: /Full-size image/ }).getAttribute("href"), /screenshots-1\.webp$/);
  await detail.getByRole("button", { name: "Screenshot 2" }).focus();
  await page.keyboard.press("ArrowRight");
  assert.equal(await page.evaluate(() => document.activeElement?.getAttribute("aria-label")), "Demo video");
  const player = gallery.locator("video");
  await player.waitFor();
  await player.evaluate(element => element.readyState >= 1 ? undefined : new Promise((resolve, reject) => {
    element.addEventListener("loadedmetadata", resolve, { once: true });
    element.addEventListener("error", () => reject(new Error("Demo video could not load")), { once: true });
  }));
  assert.ok(await player.evaluate(element => Number.isFinite(element.duration) && element.duration > 0));
  assert.equal(await player.evaluate(element => element.paused), true);
  await detail.getByRole("button", { name: "Next preview" }).click();
  await gallery.getByRole("img", { name: "Graphviz Diagrams · Screenshot 1" }).waitFor();
  assert.match(await detail.getByRole("link", { name: /Full changelog on GitHub/ }).getAttribute("href"), /CHANGELOG\.md/);
  await detail.getByRole("link", { name: "All extensions" }).click();
  await page.waitForURL(url => !url.searchParams.has("extension") && url.searchParams.get("lang") === "de");
  await detail.waitFor({ state: "hidden" });
  assert.equal(await page.getByLabel("Description language").inputValue(), "de");
  assert.equal(await search.inputValue(), "graphviz");
  assert.equal(await page.evaluate(() => document.activeElement?.dataset.extension), "diagrams");
  await page.goForward();
  await detail.getByRole("heading", { name: "Graphviz Diagrams", level: 1 }).waitFor();
  await page.goBack();
  await search.waitFor();
  await search.fill("");
  await page.getByLabel("Description language").selectOption("en");
  if (process.env.CATALOG_SCREENSHOTS) {
    await page.locator("#showcase img").evaluate(img => img.decode());
    await page.screenshot({ path: process.env.CATALOG_SCREENSHOTS + "/catalog-desktop.png" });
  }

  await page.goto(base + "catalog/?extension=wiki", { waitUntil: "domcontentloaded" });
  const wikiPage = page.getByRole("article").filter({ has: page.getByRole("heading", { name: "Wiki", level: 1 }) });
  await wikiPage.waitFor();
  const componentEdges = await wikiPage.evaluate(article => {
    const hero = article.querySelector(".store-hero").getBoundingClientRect();
    const media = article.querySelector(".store-media-frame").getBoundingClientRect();
    const links = [...article.querySelectorAll(".store-hero [data-slot=button]")].map(link => link.getBoundingClientRect());
    const logo = article.querySelector(".store-hero .store-logo").getBoundingClientRect();
    const gallery = article.querySelector(".store-media").getBoundingClientRect();
    return [Math.abs(hero.left - media.left), Math.abs(hero.right - media.right),
      Math.abs(links[0].top - links[1].top), Math.abs(links[0].top - logo.top),
      Math.abs(gallery.top - hero.bottom - 32)];

  });
  assert.ok(componentEdges.every(delta => delta <= 1), `desktop detail alignment: ${componentEdges}`);
  console.log(`Alignment: browse ${alignment} px; detail ${componentEdges} px.`);
  const wikiGallery = wikiPage.getByRole("region", { name: "Wiki gallery" });
  await wikiGallery.getByRole("img").evaluate(img => img.decode());
  if (process.env.CATALOG_SCREENSHOTS) {
    await page.screenshot({ path: process.env.CATALOG_SCREENSHOTS + "/after-desktop.png" });
  }
  await page.setViewportSize({ width: 390, height: 844 });
  const mobileEdges = await wikiPage.evaluate(article => {
    const hero = article.querySelector(".store-hero").getBoundingClientRect();
    const media = article.querySelector(".store-media-frame").getBoundingClientRect();
    return [Math.abs(hero.left - media.left), Math.abs(hero.right - media.right)];
  });
  mobileEdges.push(await wikiPage.evaluate(article => Math.abs(
    article.querySelector(".store-media").getBoundingClientRect().top -
    article.querySelector(".store-hero").getBoundingClientRect().bottom - 24)));
  assert.ok(mobileEdges.every(delta => delta <= 1), `mobile detail alignment: ${mobileEdges}`);
  console.log(`Mobile detail alignment: ${mobileEdges} px.`);
  await checkAccessibility("Mobile extension details accessibility", "#extension-body");
  await page.getByRole("button", { name: "Theme" }).click();
  await checkAccessibility("Dark extension details accessibility", "#extension-body");
  await page.getByRole("button", { name: "Theme" }).click();
  assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), "mobile detail overflow");
  if (process.env.CATALOG_SCREENSHOTS) {
    await page.screenshot({ path: process.env.CATALOG_SCREENSHOTS + "/after-mobile.png" });
  }
  await wikiGallery.scrollIntoViewIfNeeded();
  const box = await wikiGallery.boundingBox();
  const y = Math.round(box.y + box.height / 2);
  const left = Math.round(box.x + box.width * .28);
  const right = Math.round(box.x + box.width * .78);
  const cdp = await context.newCDPSession(page);
  await cdp.send("Emulation.setTouchEmulationEnabled", { enabled: true, maxTouchPoints: 1 });
  await cdp.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [{ x: right, y }] });
  await cdp.send("Input.dispatchTouchEvent", { type: "touchMove", touchPoints: [{ x: left, y }] });
  await cdp.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
  await wikiGallery.getByRole("img", { name: "Wiki · Screenshot 2" }).waitFor();
  await cdp.detach();
  await page.setViewportSize({ width: 320, height: 780 });
  assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), "320px detail overflow");
  await wikiPage.getByRole("link", { name: "All extensions" }).click();
  await page.waitForURL(base + "catalog/");
  await page.goto(base + "catalog/?extension=forms", { waitUntil: "domcontentloaded" });
  await page.getByRole("heading", { name: "Forms & Surveys", level: 1 }).waitFor();
  assert.equal(await page.locator(".store-media").count(), 0, "apps without published previews omit the gallery");
  await page.getByRole("link", { name: "All extensions" }).click();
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
