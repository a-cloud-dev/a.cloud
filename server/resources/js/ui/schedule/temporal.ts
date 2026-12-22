import type { Temporal as TemporalNamespace } from 'temporal-polyfill'

export type { TemporalNamespace }

export let Temporal: typeof TemporalNamespace

let loading: Promise<void> | null = null

async function load(): Promise<void> {
  const native = globalThis.Temporal
  if (native) {
    Temporal = native
    return
  }
  const polyfill = await import('temporal-polyfill')
  Temporal = polyfill.Temporal
}

export function ensureTemporal(): Promise<void> {
  loading ??= load()
  return loading
}
