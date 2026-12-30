import type { Errors } from '@a-cloud/ui/protocol'

type Guard = (go: () => void, stays: () => void) => void

export function createDepartures() {
  let guard: Guard | null = null
  return {
    guard: (next: Guard) => {
      guard = next
      return () => {
        if (guard === next) guard = null
      }
    },
    ask: (asks: boolean | undefined, go: () => void, answer: (errors: Errors) => void) => (asks && guard ? guard(go, () => answer({ visit: 'stayed' })) : go()),
  }
}

export type Departures = ReturnType<typeof createDepartures>
