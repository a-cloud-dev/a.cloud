import { bundledEngine } from './assets'
import { WorkerBackend } from './worker'
import type { EngineBackend, EngineKind } from './types'

export type Opened = { backend: EngineBackend; stop: () => void }

export type EngineAssetOverride = {
  workerUrl: string
  wasmUrl: string
}

async function bundledUrls(kind: EngineKind): Promise<[string, string]> {
  const bundled = bundledEngine(kind)
  if (bundled) {
    const [worker, wasm] = await Promise.all([bundled.worker(), bundled.wasm()])
    if (typeof worker === 'string' && typeof wasm === 'string') return [worker, wasm]
  }
  throw new Error(`The ${kind} engine is not installed`)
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
    : await bundledUrls(kind)
  const backend = new WorkerBackend(new Worker(worker, { type: 'module' }))
  await backend.init(wasm, fonts)
  await backend.open(kind, name, bytes)
  return { backend: backend.backend(), stop: () => backend.stop() }
}
