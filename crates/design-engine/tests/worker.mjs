import { test } from "node:test";
import { readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";
import assert from "node:assert/strict";

const root = resolve(process.env.DESIGN_ENGINE_DIST ?? fileURLToPath(new URL("../dist", import.meta.url)));
const fixtures = new URL("./fixtures/", import.meta.url);
const assets = new Set(["design-worker.js", "acloud_design_engine.js", "acloud_design_engine_bg.wasm"]);
const testFiles = new Set(["blank.figcraft", "northstar.fig", "Feather.Icons.v4.29.0.fig"]);

test("real Chromium module worker edits, renders and saves FigCraft; parses two Figma fixtures", { timeout: 120_000 }, async t => {
  const { chromium } = await import(process.env.PLAYWRIGHT_MODULE ?? "playwright");
  const browser = await chromium.launch({ executablePath: process.env.E2E_CHROMIUM });
  const server = createServer(async (req, res) => {
    try {
      const file = (req.url ?? "").slice(1);
      if (assets.has(file)) {
        res.writeHead(200, {
          "Content-Type": file.endsWith(".wasm") ? "application/wasm" : "text/javascript",
          "Content-Security-Policy": "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; connect-src 'self'",
        }).end(await readFile(resolve(root, file)));
      } else if (testFiles.has(file)) {
        res.writeHead(200, { "Content-Type": "application/octet-stream" }).end(await readFile(new URL(file, fixtures)));
      } else {
        res.writeHead(200, { "Content-Type": "text/html", "Content-Security-Policy": "default-src 'none'; worker-src 'self'; connect-src 'self'" }).end("<!doctype html><title>a.cloud Design worker test</title>");
      }
    } catch (error) {
      res.destroy(error);
    }
  });
  t.after(async () => { await browser.close(); await new Promise(resolve => server.close(resolve)); });
  await new Promise(resolve => server.listen(0, "127.0.0.1", resolve));
  const page = await browser.newPage();
  const url = `http://127.0.0.1:${server.address().port}`;
  const outgoing = [];
  page.on("request", r => { if (!r.url().startsWith(url + "/")) outgoing.push(r.url()); });
  await page.goto(url);
  const observed = await page.evaluate(async () => {
    const worker = new Worker("/design-worker.js", { type: "module" });
    let next = 0;
    const call = (op, args = {}, bytes) => new Promise((resolve, reject) => {
      const id = ++next;
      const timer = setTimeout(() => reject(new Error(op + " timed out")), 25_000);
      const receive = ({ data }) => {
        if (data.id !== id) return;
        clearTimeout(timer);
        worker.removeEventListener("message", receive);
        if (data.ok) resolve(data.result);
        else reject(new Error(op + ": " + data.error));
      };
      worker.addEventListener("message", receive);
      worker.postMessage({ id, op, args, ...(bytes ? { bytes } : {}) }, bytes ? [bytes] : []);
    });
    const load = async (name, format) => call("open", { name, format }, await (await fetch("/" + name)).arrayBuffer());
    const rejects = async action => { try { await action; return false; } catch { return true; } };

    const blank = await load("blank.figcraft", "figcraft");
    const authored = await call("rectangle.create", { x: 10, y: 20, width: 75, height: 50, name: "Original", fill: "#b50039" });
    await call("rectangle.update", { id: authored.createdId, width: 90 });
    const renamed = await call("layer.update", { id: authored.createdId, name: "Headless proof" });
    await call("layer.update", { id: authored.createdId, locked: true });
    const unlocked = await call("layer.update", { id: authored.createdId, locked: false });
    const undone = await call("undo");
    const redone = await call("redo");
    const geometry = { x: 0, y: 0, width: 128, height: 128, scale: 1 };
    const rendered = await call("render", geometry);
    const bitmap = await createImageBitmap(new Blob([rendered.bytes], { type: rendered.mime }));
    const canvas = new OffscreenCanvas(bitmap.width, bitmap.height);
    const ctx = canvas.getContext("2d");
    ctx.drawImage(bitmap, 0, 0);
    const pixel = [...ctx.getImageData(30, 30, 1, 1).data];
    const png = [...new Uint8Array(rendered.bytes).slice(0, 8)];
    const saved = await call("save");
    const reopened = await call("open", { name: "Proof.figcraft", format: "figcraft" }, saved);
    const renderLimits = await rejects(call("render", { ...geometry, width: 16000 }));
    const fakeDesign = await rejects(call("open", { name: "bad.fig", format: "fig" }, new TextEncoder().encode("not Figma").buffer));

    const createdFrame = await call("frame.create", { x: 200, y: 180, width: 340, height: 190, name: "Authoring frame", fill: "#f4f7ff" });
    const frameId = createdFrame.createdId;
    await call("frame.update", { id: frameId, width: 400, height: 240 });
    const createdText = await call("text.create", {
      parentId: frameId, x: 18, y: 20, characters: "Editable original", fontFamily: "Inter", fontSize: 24, fill: "#004070",
    });
    const textId = createdText.createdId;
    const updatedText = await call("text.update", { id: textId, characters: "Real Design text\nTwo lines", fontSize: 36, x: 24 });
    const wrongKindRefused = await rejects(call("text.update", { id: frameId, characters: "Not text" }));
    const oversizedRefused = await rejects(call("text.update", { id: textId, characters: "x".repeat(16_385) }));
    const emptyCreateRefused = await rejects(call("text.create", { characters: "  " }));
    const frameRender = await call("render", { x: 200, y: 180, width: 400, height: 240, scale: 1 });
    const frameBitmap = await createImageBitmap(new Blob([frameRender.bytes], { type: frameRender.mime }));
    const frameCanvas = new OffscreenCanvas(frameBitmap.width, frameBitmap.height);
    const frameCtx = frameCanvas.getContext("2d");
    frameCtx.drawImage(frameBitmap, 0, 0);
    const pixels = frameCtx.getImageData(0, 0, 400, 240).data;
    let glyphPixels = 0;
    for (let i = 0; i < pixels.length; i += 4) {
      // Only text ink uses this dark blue; the frame behind it has an almost white fill.
      if (pixels[i] < 30 && pixels[i + 1] < 95 && pixels[i + 2] > 80 && pixels[i + 2] < 145 && pixels[i + 3] === 255) glyphPixels++;
    }
    const frameBackgroundPixel = [...frameCtx.getImageData(390, 230, 1, 1).data];
    const authoredBytes = await call("save");
    const authoredAgain = await call("open", { name: "Authoring.figcraft", format: "figcraft" }, authoredBytes);
    const textProof = {
      frameId, textId, glyphPixels, frameBackgroundPixel, wrongKindRefused, oversizedRefused, emptyCreateRefused,
      initial: createdText.layers.find(layer => layer.id === textId),
      ended: updatedText.layers.find(layer => layer.id === textId),
      saved: authoredAgain.layers.find(layer => layer.id === textId),
      frame: authoredAgain.layers.find(layer => layer.id === frameId),
    };

    const fig = await load("northstar.fig", "fig");
    let real = await load("Feather.Icons.v4.29.0.fig", "fig");
    const genuineIssues = real.issues;
    let icon = real.layers.find(layer => layer.name === "Icon=activity");
    for (const index of real.pages) {
      if (icon) break;
      real = await call("page.select", { id: index.id });
      icon = real.layers.find(layer => layer.name === "Icon=activity");
    }
    if (!icon) throw new Error("Missing the real Figma activity component");
    await call("layer.update", { id: icon.id, name: "Activity component edited in a.cloud" });
    const realPng = await call("render");
    const converted = await call("save");
    let nativeCopy = await call("open", { name: "Feather copy.figcraft", format: "figcraft" }, converted);
    if (nativeCopy.pageId !== real.pageId) nativeCopy = await call("page.select", { id: real.pageId });
    worker.terminate();
    return {
      blank, authored, renamed, unlocked, undone, redone, reopened, png, pixel, renderLimits, fakeDesign, textProof,
      rendered: { x: rendered.x, width: rendered.width, mime: rendered.mime },
      synthetic: { layers: fig.layers.length, issues: fig.issues, source: fig.sourceFormat },
      genuine: {
        layers: real.layers.length, pages: real.pages.length, issues: genuineIssues, source: real.sourceFormat,
        pngBytes: realPng.bytes.byteLength, copyLayers: nativeCopy.layers.length,
        savedLayer: nativeCopy.layers.find(layer => layer.id === icon.id),
      },
    };
  });
  assert.equal(observed.blank.layers.length, 0);
  assert.match(observed.authored.createdId, /^\d+$/);
  assert.equal(observed.authored.layers[0].fill, "#B50039");
  assert.equal(observed.renamed.layers[0].name, "Headless proof");
  assert.equal(observed.renamed.layers[0].width, 90);
  assert.equal(observed.unlocked.layers[0].locked, false);
  assert.equal(observed.undone.layers[0].locked, true);
  assert.equal(observed.redone.layers[0].locked, false);
  assert.deepEqual(observed.png, [137, 80, 78, 71, 13, 10, 26, 10]);
  assert.deepEqual(observed.pixel, [181, 0, 57, 255]);
  assert.deepEqual(observed.rendered, { x: 0, width: 128, mime: "image/png" });
  assert.equal(observed.reopened.layers[0].name, "Headless proof");
  assert(observed.renderLimits && observed.fakeDesign);
  const proof = observed.textProof;
  assert.match(proof.frameId, /^\d+$/);
  assert.match(proof.textId, /^\d+$/);
  assert(proof.glyphPixels > 200, "expected actual rasterized text glyph pixels");
  assert.deepEqual(proof.frameBackgroundPixel, [244, 247, 255, 255]);
  assert.equal(proof.initial.text.characters, "Editable original");
  assert.equal(proof.initial.text.fontSize, 24);
  assert.equal(proof.ended.text.characters, "Real Design text\nTwo lines");
  assert.equal(proof.ended.text.fontSize, 36);
  assert.equal(proof.ended.x, 24);
  assert.equal(proof.saved.kind, "text");
  assert.equal(proof.saved.parentId, proof.frameId);
  assert.deepEqual(proof.saved.text, proof.ended.text);
  assert.equal(proof.frame.kind, "frame");
  assert.equal(proof.frame.width, 400);
  assert.equal(proof.frame.height, 240);
  assert.equal(proof.frame.fill, "#F4F7FF");
  assert(proof.wrongKindRefused && proof.oversizedRefused && proof.emptyCreateRefused);
  assert(observed.synthetic.layers >= 3);
  assert(Array.isArray(observed.synthetic.issues));
  assert.equal(observed.synthetic.source, "fig");
  assert(observed.genuine.layers >= 100);
  assert.equal(observed.genuine.pages, 2);
  assert.equal(observed.genuine.source, "fig");
  assert(observed.genuine.issues.some(issue => issue.includes("vectors without geometry")));
  assert.equal(observed.genuine.savedLayer.kind, "component");
  assert.equal(observed.genuine.savedLayer.name, "Activity component edited in a.cloud");
  assert.equal(observed.genuine.layers, observed.genuine.copyLayers);
  assert(observed.genuine.pngBytes > 500);
  assert.deepEqual(outgoing, []);
});
