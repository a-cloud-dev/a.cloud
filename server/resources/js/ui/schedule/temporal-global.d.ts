import type { Temporal as TemporalNamespace } from 'temporal-polyfill'

declare global {
  var Temporal: typeof TemporalNamespace | undefined
}
