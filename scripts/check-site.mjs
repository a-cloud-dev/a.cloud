import assert from "node:assert/strict";
import { readFile, stat } from "node:fs/promises";
import { createServer } from "node:http";
import { extname, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";

import { aNewAppHasAPageFromTheList, aRenewedPageReadsLikeABuiltOne, index, searchKnowsNewApps, serveKept, whatWasSignedLaterIsShown, withoutASoundListNothingChanges } from "./check-site-live.mjs";

const playwright = await import(process.env.PLAYWRIGHT_MODULE ?? "playwright");
const engine = process.env.SITE_BROWSER ?? "chromium";
const AxeBuilder = process.env.AXE_MODULE ? (await import(process.env.AXE_MODULE)).default : null;
const site = fileURLToPath(new URL("../target/site", import.meta.url));
const mime = { ".wasm": "application/wasm", ".html": "text/html", ".css": "text/css", ".js": "text/javascript", ".json": "application/json",
  ".svg": "image/svg+xml", ".webp": "image/webp", ".png": "image/png", ".woff2": "font/woff2" };
const PAGES = ["", "docs/", "docs/use/files/", "docs/use/calendar/", "docs/use/devices/", "docs/run/install/", "docs/build/form/", "docs/build/components/", "docs/build/charts/", "docs/build/plugin-toml/", "docs/build/wit-data/", "docs/run/permissions/",
  "apps/", "app/", ...index.packages.map(({ id }) => `apps/${id}/`), "404.html"];
const WIDTHS = [320, 375, 768, 1024, 1280, 1440, 1920];
const WIDTHS_FOR_AXE = [375, 1440];

const server = createServer(async (request, response) => {
  const { pathname } = new URL(request.url, "http://localhost");
  const path = resolve(site, "." + decodeURIComponent(pathname));
  if (!path.startsWith(site + sep)) return response.writeHead(404).end();
  try {
    const file = (await stat(path)).isDirectory() ? resolve(path, "index.html") : path;
    response.writeHead(200, { "content-type": mime[extname(file)] ?? "application/octet-stream" }).end(await readFile(file));
  } catch {
    response.writeHead(404).end();
  }
});
await new Promise(done => server.listen(0, "127.0.0.1", done));
const base = `http://127.0.0.1:${server.address().port}/a.cloud/`;

async function open(browser, options, path) {
  const context = await browser.newContext({ reducedMotion: "reduce", ...options });
  await context.addInitScript(() => Object.defineProperty(navigator, "platform", { get: () => "Win32" }));
  await serveKept(context);
  const page = await context.newPage();
  const errors = [];
  page.on("pageerror", error => errors.push(String(error)));
  page.on("console", message => message.type() === "error" && errors.push(message.text()));
  page.on("response", answer => answer.status() >= 400 && errors.push(`${answer.status()} ${answer.url()}`));
  await page.goto(base + path);
  return { page, close: async () => { assert.deepEqual(errors, [], path); await context.close(); } };
}

async function everyPageFits(browser) {
  const wrong = [];
  for (const colorScheme of ["light", "dark"]) {
    for (const path of PAGES) {
      const { page, close } = await open(browser, { colorScheme }, path);
      for (const width of WIDTHS) {
        await page.setViewportSize({ width, height: 900 });
        const over = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
        if (over > 0) wrong.push(`${path} is ${over} pixels too wide at ${width}`);
        if (!AxeBuilder || !WIDTHS_FOR_AXE.includes(width)) continue;
        const { violations } = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"]).analyze();
        for (const { id, nodes } of violations) wrong.push(`${path} ${colorScheme} ${width}: ${id} ${nodes.map(node => node.target).join(", ")}`);
      }
      await close();
    }
  }
  assert.deepEqual(wrong, []);
}

async function homeWorksWithoutScripts(browser) {
  const { page, close } = await open(browser, { javaScriptEnabled: false }, "");
  assert.ok(await page.getByRole("heading", { level: 1 }).isVisible());
  assert.ok(await page.locator(".first img:visible").count() > 0);
  assert.equal(await page.locator("[data-apps] > li").count(), index.packages.length);
  assert.equal(await page.locator("[data-search]:visible, [data-theme-switch]:visible").count(), 0);
  await close();
}

async function searchFindsAPage(browser) {
  const { page, close } = await open(browser, {}, "");
  await page.keyboard.press("/");
  const input = page.getByRole("combobox");
  await input.fill("restore backup");
  await page.getByRole("option").first().waitFor();
  await input.press("ArrowDown");
  assert.equal(await page.getByRole("option").nth(1).getAttribute("aria-selected"), "true");
  await input.fill("zzzz");
  await page.getByText("Nothing found").waitFor();
  await input.fill("calendar");
  await page.getByRole("option").first().waitFor();
  await input.press("Enter");
  await page.waitForURL(base + "apps/calendar/");
  await close();
}

async function buttonsDoTheirWork(browser) {
  const { page, close } = await open(browser, { ...(engine === "chromium" && { permissions: ["clipboard-read", "clipboard-write"] }), colorScheme: "light" }, "");
  await page.locator("#install figure").hover();
  await page.locator("#install .copy").click();
  await page.getByRole("button", { name: "Copied" }).waitFor();
  if (engine === "chromium") assert.match(await page.evaluate(() => navigator.clipboard.readText()), /^git clone --depth 1 --branch v\d/);
  await page.getByRole("button", { name: "Light or dark" }).click();
  await page.reload();
  assert.equal(await page.locator("html").getAttribute("data-theme"), "dark");
  await close();
}

async function sideListShowsWhereYouAre(browser) {
  const { page, close } = await open(browser, { viewport: { width: 1440, height: 900 } }, "docs/build/wit-people/");
  assert.ok(await page.locator(".sidebar [aria-current=page]").last().isVisible());
  await page.waitForFunction(() => {
    const rect = document.querySelector(".sidebar [aria-current=page]")?.getBoundingClientRect();
    return rect && rect.top >= 0 && rect.bottom <= innerHeight;
  }, undefined, { timeout: 5000 });
  assert.equal(await page.evaluate(() => scrollY), 0);
  await close();
}

async function menusOpenOnAPhone(browser) {
  const viewport = { width: 375, height: 812 };
  const docs = await open(browser, { viewport }, "docs/build/form/");
  await docs.page.locator(".sl-menu-button").click();
  assert.ok(await docs.page.getByRole("link", { name: "Boards" }).isVisible());
  await docs.close();
  const app = await open(browser, { viewport }, "apps/calendar/");
  await app.page.getByRole("button", { name: "Menu" }).click();
  assert.ok(await app.page.locator("#ways").getByRole("link", { name: "Docs" }).isVisible());
  await app.page.keyboard.press("Escape");
  await app.page.locator(".gallery button").first().click();
  await app.page.locator("#shot-1").getByRole("button", { name: "Next picture" }).click();
  assert.ok(await app.page.locator("#shot-2").isVisible());
  assert.ok(await app.page.locator("#shot-1").isHidden());
  await app.close();
}

let browser;
try {
  browser = await playwright[engine].launch({ executablePath: process.env[`E2E_${engine.toUpperCase()}`], args: engine === "chromium" && process.env.E2E_LOW_MEMORY ? ["--single-process", "--no-zygote", "--disable-gpu"] : [] });
  const checks = [homeWorksWithoutScripts, searchFindsAPage, searchHandbook, buttonsDoTheirWork, sideListShowsWhereYouAre, menusOpenOnAPhone, whatWasSignedLaterIsShown, aNewAppHasAPageFromTheList, searchKnowsNewApps, withoutASoundListNothingChanges, aRenewedPageReadsLikeABuiltOne, everyPageFits];
  for (const check of checks) await check(browser, base);
} finally {
  await browser?.close();
  server.close();
}

async function searchHandbook(browser) {
  const { page, close } = await open(browser, {}, "docs/");
  await page.getByRole("button", { name: /^Search\b/ }).click();
  await page.locator("site-search input").fill("calendar");
  await page.locator('site-search a[href*="/docs/use/calendar/"]').first().click();
  await page.waitForURL(/\/docs\/use\/calendar\//);
  await close();
}
