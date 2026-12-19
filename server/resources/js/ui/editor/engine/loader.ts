import { WorkerBackend } from './worker'
import type { EngineBackend, EngineKind } from './types'

export type Opened = { backend: EngineBackend; stop: () => void }

export type EngineAssetOverride = {
  workerUrl: string
  wasmUrl: string
}

const WORKERS = import.meta.glob('../../../generated/editor/*/worker.js', { query: '?worker&url', import: 'default' })

const WASMS = import.meta.glob('../../../generated/editor/*/acloud_editor_wasm_bg.wasm', { query: '?url', import: 'default' })

async function urlFor(table: Record<string, () => Promise<unknown>>, kind: EngineKind, file: string): Promise<string> {
  const load = table[`../../../generated/editor/${kind}/${file}`]
  const url = load ? await load() : null
  if (typeof url !== 'string') throw new Error(`The ${kind} engine is not installed`)
  return url
}

export async function openBackend(
  kind: EngineKind,
  name: string,
  bytes: Uint8Array,
  fonts: readonly Uint8Array[],
  override?: EngineAssetOverride,
): Promise<Opened> {
  const [worker, wasm] = override
    ? [override.workerUrl, override.wasmUrl]
    : await Promise.all([urlFor(WORKERS, kind, 'worker.js'), urlFor(WASMS, kind, 'acloud_editor_wasm_bg.wasm')])
  const backend = new WorkerBackend(new Worker(worker, { type: 'module' }))
  await backend.init(wasm, fonts)
  await backend.open(kind, name, bytes)
  return { backend: backend.backend(), stop: () => backend.stop() }
}
