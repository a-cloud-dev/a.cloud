import { useState } from 'react'
import { firstOffered } from '../firstOffered'
import { plain } from '../plain'
import { around } from '../keys'
import { isSameEntry, type PersonEntry } from './entries'

export type Found = { query: string; people: readonly PersonEntry[] }

function fits(person: PersonEntry, words: string): boolean {
  const text = plain(`${person.title} ${person.description ?? ''}`)
  return plain(words).split(/\s+/).every((word) => text.includes(word))
}

type State = { open: boolean; walked: number | null; isOffering?: boolean }

export function useSuggestions(text: string, found: Found | undefined, chosen: readonly PersonEntry[]) {
  const [state, set] = useState<State>({ open: true, walked: null })
  const needle = text.trim()
  const asked = found?.query.trim()
  const matching = asked !== undefined && (needle !== '' ? asked !== '' : state.isOffering === true) && needle.startsWith(asked) ? (found?.people ?? []).filter((person) => (asked === needle || fits(person, needle)) && !chosen.some((held) => isSameEntry(held, person))) : []
  const shown = state.open ? matching : []
  const active = Math.min(state.walked ?? (needle === '' ? -1 : firstOffered(needle, shown.map((person) => [person.id, person.title, person.description]))), shown.length - 1)
  return {
    shown,
    active,
    matching,
    isWalked: state.walked !== null,
    highlighted: shown[active],
    reset: () => set({ open: true, walked: null }),
    offer: () => set({ open: true, walked: null, isOffering: true }),
    close: () => set({ open: false, walked: null }),
    step: (by: number) =>
      set(shown.length === 0 ? { ...state, open: true, walked: null } : { ...state, open: true, walked: active < 0 ? (by > 0 ? 0 : shown.length - 1) : around(active + by, shown.length) }),
  }
}
