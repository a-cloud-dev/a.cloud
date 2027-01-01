import assert from "node:assert/strict";
import { generateKeyPairSync, sign } from "node:crypto";
import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";

const REGISTRY = "https://raw.githubusercontent.com/a-cloud-dev/registry/main/";
const KEPT = new URL("../target/site-sources/registry/", import.meta.url);
const HOSTILE = '</template><img src=x onerror="window.broken=1"><script>window.broken=1</script>';
const ASKED = {
  serves: [{ path: "/caldav", name: { en: "Calendars" } }],
  signing: { push: { why: { en: "Sends news" } }, pass: { kind: "rsa-sha256", why: { en: HOSTILE } } },
  readsAll: [{ kinds: ["text/calendar"], why: { en: "Finds dates" } }],
};
const SAID = {
  devices: ["Answer programs at /caldav", "Calendar, sync and other programs talk to it there with an app password."],
  keys: ['Sign with the key "push"', "others accept as coming from you. The app says: Sends news.", 'Sign in your name with its own key "pass"', `The app says: ${HOSTILE}.`],
  files: ["Ask each person to read all their files of type text/calendar", "may read, but not change them. The app says: Finds dates."],
};
const FAR_AWAY = "https://evil.example/";

const kept = name => readFile(fileURLToPath(new URL(name, KEPT)));
export const index = JSON.parse(await kept("index.json"));
const { publicKey, privateKey } = generateKeyPairSync("ed25519");
const key = Buffer.from(publicKey.export({ format: "jwk" }).x, "base64url").toString("hex");
const mime = name => (name.endsWith(".svg") ? "image/svg+xml" : name.endsWith(".png") ? "image/png" : name.endsWith(".webp") ? "image/webp" : "text/plain");

export async function serveKept(context) {
  await context.route(`${REGISTRY}**`, async route => {
    const name = route.request().url().slice(REGISTRY.length);
    await route.fulfill({ body: await kept(name), contentType: mime(name), headers: { "access-control-allow-origin": "*" } });
  });
}

async function serveList(context, list, { isForged = false, isAway = false } = {}) {
  const body = Buffer.from(JSON.stringify(list));
  const signature = sign(null, isForged ? Buffer.from("another list") : body, privateKey).toString("hex");
  const [icon, picture] = [index.packages[0].icon, index.packages[0].screenshots[0].file];
  const drawn = name => kept(`${index.packages[0].id}/${index.packages[0].version}/${name}`);
  const asked = [];
  await context.route("**/a.cloud/apps.json", async route => {
    const answer = await route.fetch();
    await route.fulfill({ response: answer, json: { ...(await answer.json()), key } });
  });
  await context.route(url => !url.href.startsWith("http://127.0.0.1"), async route => {
    const url = route.request().url();
    asked.push(url);
    if (isAway) return route.abort();
    const headers = { "access-control-allow-origin": "*" };
    if (url === `${REGISTRY}index.json`) return route.fulfill({ body, headers });
    if (url === `${REGISTRY}index.json.sig`) return route.fulfill({ body: signature, headers });
    await route.fulfill({ body: await drawn(url.endsWith(".svg") ? icon : picture), contentType: mime(url.endsWith(".svg") ? icon : picture), headers });
  });
  return asked;
}

function changed() {
  const list = structuredClone(index);
  const [first, second, third] = list.packages;
  const added = { ...structuredClone(first), ...ASKED, id: "boats", version: "0.1.0", names: { en: "Boats" }, summaries: { en: HOSTILE }, descriptions: { en: `${HOSTILE}\n\n- ${HOSTILE}` }, scopes: [HOSTILE, "acloud:platform/sql"], category: HOSTILE, downloadUrl: "javascript:window.broken=1" };
  added.changelog = [{ version: "0.1.0", date: HOSTILE, entries: { en: [HOSTILE] } }];
  for (const path of [`${FAR_AWAY}x.webp`, "../../x.webp"]) {
    added.screenshots.push({ file: path, alt: { en: "Far" } });
    added.artwork.push({ ...added.artwork[0], path });
  }
  second.version = "99.0.0";
  second.names = { en: "Renamed" };
  list.packages = [first, second, third, ...list.packages.slice(3), added];
  list.withdrawn = [{ id: third.id, versions: "all", action: "stop", reason: {} }];
  return { list, newer: second.id, gone: third.id, kept: first.id };
}

async function visit(browser, base, path, list, options = {}) {
  const context = await browser.newContext({ reducedMotion: "reduce", ...options.context });
  const asked = await serveList(context, list, options);
  await options.prepare?.(context);
  const page = await context.newPage();
  const errors = [];
  page.on("pageerror", error => errors.push(String(error)));
  await page.goto(`${base}${path}`);
  return { page, asked, close: async () => { assert.deepEqual(errors, [], path); assert.equal(await page.evaluate(() => window.broken), undefined); await context.close(); } };
}

const card = (page, id) => page.locator(`[data-apps] > [data-app="${id}"]`);

export async function whatWasSignedLaterIsShown(browser, base) {
  const { list, newer, gone } = changed();
  for (const path of ["", "apps/"]) {
    const { page, asked, close } = await visit(browser, base, path, list);
    await card(page, "boats").waitFor();
    assert.equal(await card(page, "boats").locator("[data-is=summary]").textContent(), HOSTILE);
    assert.equal(await card(page, newer).locator("[data-is=name]").textContent(), "Renamed");
    assert.equal(await card(page, gone).count(), 0);
    assert.equal(await page.locator(`[data-step="${gone}"]`).count(), 0);
    assert.ok(asked.every(url => url.startsWith(REGISTRY)), asked.join("\n"));
    await card(page, "boats").locator("[data-is=name]").click();
    await page.waitForURL(`${base}app/?id=boats`);
    await page.getByRole("heading", { level: 1, name: "Boats" }).waitFor();
    await close();
  }
}

export async function aNewAppHasAPageFromTheList(browser, base) {
  const { list, kept: known, gone } = changed();
  const { page, asked, close } = await visit(browser, base, "app/?id=boats", list);
  await page.getByRole("heading", { level: 1, name: "Boats" }).waitFor();
  assert.equal(await page.locator(".said p").textContent(), HOSTILE);
  assert.equal(await page.locator(".said li").textContent(), HOSTILE);
  assert.equal(await page.locator("[data-source]").count(), 0);
  assert.equal(await page.locator(".gallery img").count(), index.packages[0].screenshots.length);
  assert.ok((await page.locator('[data-group="others"]').textContent()).includes(HOSTILE));
  for (const [group, sentences] of Object.entries(SAID)) {
    const text = await page.locator(`[data-group="${group}"]`).textContent();
    for (const sentence of sentences) assert.ok(text.includes(sentence), `${group}: ${sentence}`);
  }
  assert.ok(asked.every(url => url.startsWith(REGISTRY)), asked.join("\n"));
  await page.locator(".gallery button").first().click();
  await page.locator("#shot-1").getByRole("button", { name: "Next picture" }).click();
  assert.ok(await page.locator("#shot-2").isVisible() && await page.locator("#shot-1").isHidden());
  await page.goto(`${base}app/?id=${known}`);
  await page.waitForURL(`${base}apps/${known}/`);
  for (const path of [`apps/${gone}/`, "app/?id=nobody", "app/?id=__proto__", "app/"]) {
    await page.goto(base + path);
    await page.getByText("This app is not in the App Store any more.").waitFor();
  }
  await close();
}

export async function searchKnowsNewApps(browser, base) {
  const { list, gone } = changed();
  const { page, close } = await visit(browser, base, "", list);
  await page.keyboard.press("/");
  await page.getByRole("combobox").fill("boats");
  await page.locator('#hits a[href$="app/?id=boats"]').waitFor();
  await page.getByRole("combobox").fill(gone);
  assert.equal(await page.locator(`#hits a[href$="/apps/${gone}/"]`).count(), 0);
  await close();
}

export async function withoutASoundListNothingChanges(browser, base) {
  const { list, kept: known } = changed();
  const older = { ...list, generated_at: 1 };
  const broken = { ...list, packages: "none" };
  for (const path of ["", "apps/", `apps/${known}/`]) {
    const still = await visit(browser, base, path, list, { context: { javaScriptEnabled: false } });
    const before = await still.page.locator("main").innerText();
    await still.page.context().close();
    for (const [wrong, options] of [[list, { isForged: true }], [list, { isAway: true }], [older, {}], [broken, {}]]) {
      const { page, close } = await visit(browser, base, path, wrong, options);
      await page.waitForLoadState("networkidle");
      assert.equal(stripped(await page.locator("main").innerText()), stripped(before), path);
      await close();
    }
  }
}

const stripped = text => text.replaceAll(/^(Copy)?\s*$/gm, "").replaceAll(/\s+/g, " ").trim();

export async function aRenewedPageReadsLikeABuiltOne(browser, base) {
  for (const { id } of index.packages) {
    const read = async prepare => {
      const { page, close } = await visit(browser, base, `apps/${id}/`, index, { prepare });
      await page.waitForLoadState("networkidle");
      await page.evaluate(() => document.querySelectorAll("details").forEach(one => (one.open = true)));
      const text = await page.locator("main").innerText();
      const pictures = await page.locator("main img").evaluateAll(all => all.map(one => [one.alt, one.src.split("/").at(-1)]));
      const isLive = await page.locator('main img[src^="https:"]').count() > 0;
      await close();
      return { text: text.replaceAll(/\s+/g, " "), pictures, isLive };
    };
    const built = await read();
    const renewed = await read(context => context.route(`**/apps/${id}/`, async route => {
      const answer = await route.fetch();
      const html = (await answer.text()).replace(/(data-page="[^"]+" data-version=")[^"]+/, "$10.0.0");
      await route.fulfill({ response: answer, body: html });
    }));
    assert.ok(!built.isLive && renewed.isLive, id);
    assert.equal(renewed.text, built.text);
    assert.deepEqual(renewed.pictures, built.pictures);
  }
}
