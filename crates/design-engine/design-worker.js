import init, { DesignEngine } from "./acloud_design_engine.js";

const maxFile = 32 * 1024 * 1024;
const maxLiveFrame = 16 * 1024 * 1024;
const operations = new Set(["new", "snapshot", "rectangle.create", "rectangle.update", "layer.update", "page.select", "undo", "redo"]);
let engine;
let initializing;

function initEngine() {
  initializing ??= init().then(() => { engine = new DesignEngine(); });
  return initializing;
}

function wire([json, ...data]) {
  const result = JSON.parse(json);
  const frames = data.map(bytes => bytes.buffer);
  if ("state" in result) result.frames = frames;
  return [result, frames];
}

function binary(bytes) {
  const result = bytes.buffer;
  return [result, [result]];
}

async function perform({ op, args = {}, bytes }) {
  if (!engine) throw new WebAssembly.RuntimeError("The Design engine stopped. Reopen this file to restore it.");
  if (!args || typeof args !== "object" || Array.isArray(args)) throw new Error("Invalid Design arguments.");
  switch (op) {
    case "open":
      if (!(bytes instanceof ArrayBuffer) || !bytes.byteLength || bytes.byteLength > maxFile) throw new Error("Design files must be between 1 byte and 32 MiB.");
      if (args.format !== "figcraft" && args.format !== "fig") throw new Error("Unsupported Design format.");
      return [JSON.parse(engine.open(args.format, typeof args.name === "string" ? args.name : "Design", new Uint8Array(bytes)))];
    case "save":
      return binary(engine.save());
    case "live.copy":
      return binary(engine.live_copy());
    case "live.hello":
      return binary(engine.live_hello());
    case "live.apply":
      // An invalid host frame must fence the runtime too. Avoid copying oversized input into Wasm.
      return wire(engine.live_apply(bytes instanceof ArrayBuffer && bytes.byteLength <= maxLiveFrame ? new Uint8Array(bytes) : new Uint8Array()));
    case "live.fence":
      return wire(engine.live_fence());
    case "live.presence":
      return wire(engine.live_presence(JSON.stringify(args)));
    case "render": {
      const [metadata, image] = engine.render(JSON.stringify(args));
      const data = image.buffer;
      return [{ ...JSON.parse(metadata), bytes: data }, [data]];
    }
    default:
      if (!operations.has(op)) throw new Error("Unsupported Design operation.");
      return wire(engine.command(op, JSON.stringify(args)));
  }
}

let queue = Promise.resolve();
self.addEventListener("message", ({ data }) => {
  const id = data?.id;
  if (!Number.isSafeInteger(id) || id < 0) return;
  queue = queue.then(async () => {
    try {
      await initEngine();
      const [result, transfer = []] = await perform(data);
      self.postMessage({ id, ok: true, result }, transfer);
    } catch (error) {
      // Only a WebAssembly trap is fatal to the instance. Format/parser refusal remains recoverable.
      const trapped = error instanceof WebAssembly.RuntimeError;
      if (trapped) {
        engine = undefined;
      }
      const message = error instanceof Error ? error.message : "The Design engine failed.";
      self.postMessage({ id, ok: false, error: message.slice(0, 1000), trapped });
    }
  });
});
