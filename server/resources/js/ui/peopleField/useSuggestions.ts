import { useState } from 'react'
import { plain } from '../plain'
import { isSameEntry, type PersonEntry } from './entries'

export type Found = { query: string; people: readonly PersonEntry[] }

function fits(person: PersonEntry, words: string): boolean {
  const text = plain(`${person.title} ${person.description ?? ''}`)
  return plain(words).split(/\s+/).every((word) => text.includes(word))
}

export function useSuggestions(text: string, found: Found | undefined, chosen: readonly PersonEntry[]) {
  const [state, set] = useState({ open: true, active: 0 })
  const needle = text.trim()
  const asked = found?.query.trim() ?? ''
  const matching = asked !== '' && needle.startsWith(asked) ? (found?.people ?? []).filter((person) => (asked === needle || fits(person, needle)) && !chosen.some((held) => isSameEntry(held, person))) : []
  const shown = state.open ? matching : []
  const active = Math.min(state.active, Math.max(0, shown.length - 1))
  return {
    shown,
    active,
    matching,
    highlighted: shown[active],
    reset: () => set({ open: true, active: 0 }),
    close: () => set({ open: false, active: 0 }),
    step: (by: number) =>
      set(shown.length === 0 ? { open: true, active: 0 } : { open: true, active: (active + by + shown.length) % shown.length }),
  }
}
