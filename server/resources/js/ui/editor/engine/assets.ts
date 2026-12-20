import type { EngineKind } from './types'

type Assets = Partial<Record<string, () => Promise<unknown>>>

const WORKERS: Assets = import.meta.glob('../../../generated/editor/*/worker.js', { query: '?worker&url', import: 'default' })
const WASMS: Assets = import.meta.glob('../../../generated/editor/*/acloud_editor_wasm_bg.wasm', { query: '?url', import: 'default' })

export function bundledEngine(kind: EngineKind) {
  const base = `../../../generated/editor/${kind}`
  const worker = WORKERS[`${base}/worker.js`]
  const wasm = WASMS[`${base}/acloud_editor_wasm_bg.wasm`]
  return worker && wasm ? { worker, wasm } : null
}
