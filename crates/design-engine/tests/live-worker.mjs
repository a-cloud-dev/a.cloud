import { test } from "node:test";
import { readFile, mkdtemp, open, rm } from "node:fs/promises";
import { spawn } from "node:child_process";
import { createServer } from "node:http";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { tmpdir } from "node:os";
import { once } from "node:events";
import assert from "node:assert/strict";

class Authority {
  constructor(binary) {
    this.process = spawn(binary, { stdio: ["pipe", "pipe", "inherit"] });
    this.iterator = this.process.stdout[Symbol.asyncIterator]();
    this.buffer = Buffer.alloc(0);
  }

  async take(length) {
    while (this.buffer.length < length) {
      const { value, done } = await this.iterator.next();
      if (done) throw new Error("The native authority exited.");
      this.buffer = Buffer.concat([this.buffer, value]);
    }
    const result = this.buffer.subarray(0, length);
    this.buffer = this.buffer.subarray(length);
    return result;
  }

  async call(op, meta, ...parts) {
    const header = Buffer.from(JSON.stringify({ op, ...meta, parts: parts.map(part => part.length) }));
    const prefix = Buffer.alloc(4);
    prefix.writeUInt32BE(header.length);
    this.process.stdin.write(Buffer.concat([prefix, header, ...parts]));
    const headerSize = (await this.take(4)).readUInt32BE();
    assert(headerSize > 0 && headerSize <= 4096);
    const reply = JSON.parse((await this.take(headerSize)).toString());
    const body = [];
    for (const length of reply.parts) body.push(await this.take(length));
    return { reply, body };
  }

  async close() {
    if (this.process.exitCode !== null) return;
    const exited = once(this.process, "exit");
    this.process.stdin.end();
    await exited;
  }
}

const executable = process.env.DESIGN_TEST_AUTHORITY;
const root = resolve(process.env.DESIGN_ENGINE_DIST ?? fileURLToPath(new URL("../dist", import.meta.url)));

test("native headless workers converge through the actual Design authority, only acknowledging durable edits", {
  skip: !executable && "Set DESIGN_TEST_AUTHORITY to the native a.cloud FigCraft authority executable",
  timeout: 120_000,
}, async t => {
  const { chromium } = await import(process.env.PLAYWRIGHT_MODULE ?? "playwright");
  const source = await readFile(new URL("./fixtures/blank.figcraft", import.meta.url));
  const syntheticFigma = await readFile(new URL("./fixtures/northstar.fig", import.meta.url));
  const checkpoints = await mkdtemp(resolve(tmpdir(), "acloud-live-proof-"));
  const authority = new Authority(executable);
  const state = await authority.call("init", {}, source, Buffer.alloc(0));
  assert.equal(state.reply.status, "ready");

  const resources = new Set(["design-worker.js", "acloud_design_engine.js", "acloud_design_engine_bg.wasm"]);
  const server = createServer(async (req, res) => {
    try {
      const file = (req.url ?? "").slice(1);
      if (resources.has(file)) {
        res.writeHead(200, {
          "Content-Type": file.endsWith(".wasm") ? "application/wasm" : "text/javascript",
          "Content-Security-Policy": "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; connect-src 'self'",
        });
        res.end(await readFile(resolve(root, file)));
      } else {
        res.writeHead(200, { "Content-Type": "text/html", "Content-Security-Policy": "default-src 'none'; worker-src 'self'" });
        res.end("<!doctype html><title>a.cloud native live protocol test</title>");
      }
    } catch (error) {
      res.destroy(error);
    }
  });
  const browser = await chromium.launch({ executablePath: process.env.E2E_CHROMIUM });
  t.after(async () => {
    await browser.close();
    if (server.listening) await new Promise(resolve => server.close(resolve));
    await authority.close();
    await rm(checkpoints, { recursive: true, force: true });
  });
  await new Promise(resolve => server.listen(0, "127.0.0.1", resolve));
  const url = `http://127.0.0.1:${server.address().port}`;
  const outgoing = [];
  const page = await browser.newPage();
  page.on("request", r => { if (!r.url().startsWith(url + "/")) outgoing.push(r.url()); });
  await page.goto(url);

  const peers = new Map();
  async function createClient(name) {
    await page.evaluate(label => {
      window.clients ??= new Map();
      const worker = new Worker("/design-worker.js", { type: "module" });
      window.clients.set(label, { worker, id: 0 });
    }, name);
    return async (op, args = {}, bytes) => {
      const data = await page.evaluate(({ name, op, args, data }) => new Promise((resolve, reject) => {
        const client = window.clients.get(name);
        const id = ++client.id;
        const timer = setTimeout(() => reject(new Error(`${name}/${op}: timeout`)), 15_000);
        const receive = ({ data }) => {
          if (data.id !== id) return;
          clearTimeout(timer);
          client.worker.removeEventListener("message", receive);
          if (!data.ok) { reject(new Error(data.error)); return; }
          const result = data.result;
          if (result instanceof ArrayBuffer) resolve({ binary: [...new Uint8Array(result)] });
          else {
            if (result.frames) result.frames = result.frames.map(frame => [...new Uint8Array(frame)]);
            resolve(result);
          }
        };
        client.worker.addEventListener("message", receive);
        if (data) {
          const bytes = Uint8Array.from(data).buffer;
          client.worker.postMessage({ id, op, args, bytes }, [bytes]);
        } else {
          client.worker.postMessage({ id, op, args });
        }
      }), { name, op, args, data: bytes ? [...bytes] : null });
      return data.binary ? Buffer.from(data.binary) : data;
    };
  }

  async function deliver({ reply, body }) {
    assert.equal(reply.status, "ready");
    for (const [index, destination] of (reply.deliveries ?? []).entries()) {
      for (const [peer, target] of peers) {
        if (destination.to === "peer" && destination.peer !== peer || destination.to === "others" && destination.peer === peer) continue;
        target.state = await target.call("live.apply", {}, body[index]);
        for (const response of target.state.frames) {
          await deliver(await authority.call("receive", { peer }, Buffer.from(response)));
        }
      }
    }
  }

  async function join(name, role) {
    const call = await createClient(name);
    await call("open", { name: "Team.figcraft", format: "figcraft" }, source);
    const hello = await call("live.hello");
    await assert.rejects(call("rectangle.create"), /not ready/);
    const welcomed = await authority.call("join", { role, name }, hello);
    const peer = welcomed.reply.peer;
    assert(Number.isSafeInteger(peer));
    const client = { peer, call, state: null };
    peers.set(peer, client);
    await deliver(welcomed);
    assert.equal(client.state.state, "live");
    assert.equal(client.state.readOnly, role === "view");
    return client;
  }

  async function checkpoint(client, result) {
    assert.equal(result.pending, true);
    assert.equal(result.frames.length, 1);
    const record = await authority.call("receive", { peer: client.peer }, Buffer.from(result.frames[0]));
    assert.equal(record.reply.status, "pending");
    assert(!record.reply.deliveries, "The authority must not send ACKs before checkpoint durability");
    assert.equal(record.body.length, 3);
    return record;
  }

  async function commit(record) {
    const filename = resolve(checkpoints, `seq-${record.reply.seq}`);
    const file = await open(filename, "wx");
    try {
      await file.writeFile(Buffer.concat(record.body));
      await file.sync();
    } finally { await file.close(); }
    const directory = await open(checkpoints, "r");
    try { await directory.sync(); } finally { await directory.close(); }
    await deliver(await authority.call("commit", {}));
  }

  const ada = await join("Ada", "edit");
  const ben = await join("Ben", "edit");
  const viewer = await join("Kim", "view");
  await assert.rejects(viewer.call("rectangle.create"), /read-only/);
  const figma = await createClient("Figma");
  await figma("open", { name: "Northstar.fig", format: "fig" }, syntheticFigma);
  await assert.rejects(figma("live.hello"), /Figma originals/);
  const first = await ada.call("rectangle.create", { x: 25, y: 30, width: 120, height: 80, name: "Ada rectangle" });
  assert.match(first.snapshot.createdId, /^\d+$/);
  const pending = await checkpoint(ada, first);
  assert.equal((await ben.call("snapshot")).layers.length, 0);
  await assert.rejects(ada.call("rectangle.update", { id: first.snapshot.createdId, width: 150 }), /confirm the previous edit/);
  await assert.rejects(ada.call("save"), /live document/);
  await commit(pending);
  assert.equal(ada.state.pending, false);
  assert.equal(ada.state.seq, "1");
  assert.equal((await ben.call("snapshot")).layers[0].name, "Ada rectangle");
  assert.equal((await viewer.call("snapshot")).layers[0].id, first.snapshot.createdId);

  const second = await ben.call("rectangle.create", { x: 210, y: 60, width: 60, height: 80, name: "Ben rectangle" });
  assert.notEqual(second.snapshot.createdId, first.snapshot.createdId);
  await commit(await checkpoint(ben, second));
  assert.deepEqual((await ada.call("snapshot")).layers.map(layer => layer.name), ["Ada rectangle", "Ben rectangle"]);
  assert.equal((await viewer.call("snapshot")).layers.length, 2);
  assert.equal(ben.state.pending, false);
  assert.equal(first.snapshot.canUndo, false);
  const rename = await ada.call("layer.update", { id: first.snapshot.createdId, name: "Ada confirmed rename" });
  await commit(await checkpoint(ada, rename));
  assert.equal((await ben.call("snapshot")).layers[0].name, "Ada confirmed rename");
  await assert.rejects(ada.call("undo"), /undo and redo/);
  const presence = await ben.call("live.presence", { x: 20, y: 30, selection: [second.snapshot.createdId] });
  assert.equal(presence.frames.length, 1);
  await deliver(await authority.call("receive", { peer: ben.peer }, Buffer.from(presence.frames[0])));
  const remote = ada.state.peers.find(peer => peer.name === "Ben");
  assert.deepEqual({ x: remote?.cursor?.x, y: remote?.cursor?.y }, { x: 20, y: 30 });
  assert.deepEqual(remote?.selection, [second.snapshot.createdId]);
  const halted = await ben.call("live.apply", {}, Buffer.alloc(0));
  assert.equal(halted.state, "fenced");
  assert.equal(halted.readOnly, true);
  await assert.rejects(ben.call("rectangle.create"), /not ready/);
  await assert.rejects(ben.call("save"), /live document/);
  const copy = await ben.call("live.copy");
  assert.equal(copy.readUInt32LE(0), 0x04034b50);
  await assert.rejects(ben.call("live.hello"), /fresh worker/);
  peers.delete(ben.peer);
  await deliver(await authority.call("leave", { peer: ben.peer }));
  const reopened = await join("Ben reopened", "edit");
  assert.notEqual(reopened.peer, ben.peer);
  assert.deepEqual((await reopened.call("snapshot")).layers.map(layer => layer.name), ["Ada confirmed rename", "Ben rectangle"]);
  assert.deepEqual(outgoing, []);
});
