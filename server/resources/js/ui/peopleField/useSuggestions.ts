import { useState } from 'react'
import { isSameEntry, type PersonEntry } from './entries'

export type Found = { query: string; people: readonly PersonEntry[] }

export function useSuggestions(text: string, found: Found | undefined, chosen: readonly PersonEntry[]) {
  const [state, set] = useState({ open: true, active: 0, walked: false })
  const needle = text.trim()
  const asked = found?.query.trim() ?? ''
  const matching = asked !== '' && needle.startsWith(asked) ? (found?.people ?? []).filter((person) => !chosen.some((held) => isSameEntry(held, person))) : []
  const shown = state.open ? matching : []
  const active = Math.min(state.active, Math.max(0, shown.length - 1))
  return {
    shown,
    active,
    matching,
    highlighted: state.walked || asked === needle ? shown[active] : undefined,
    reset: () => set({ open: true, active: 0, walked: false }),
    close: () => set({ open: false, active: 0, walked: false }),
    step: (by: number) =>
      set(shown.length === 0 ? { open: true, active: 0, walked: false } : { open: true, active: (active + by + shown.length) % shown.length, walked: true }),
  }
}
