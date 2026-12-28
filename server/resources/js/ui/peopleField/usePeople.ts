import { useState, type ClipboardEvent, type KeyboardEvent, type RefObject } from 'react'
import { useT } from '@/i18n'
import { mayBeAddress } from '../firstOffered'
import { vertical } from '../keys'
import { useDebouncedCallback } from '../hooks/debounce'
import { added, allEntries, exactEntry, splitEntries, typedEntry, type PersonEntry } from './entries'
import { useSuggestions, type Found } from './useSuggestions'

const SEARCH_MS = 200

export type PeopleState = {
  value: readonly PersonEntry[]
  onChange: (people: PersonEntry[]) => void
  found?: Found
  onSearch?: (query: string) => void
  suggestedOnly?: boolean
}

type PeopleRefs = { input: RefObject<HTMLInputElement | null>; chips: RefObject<(HTMLElement | null)[]> }

export function usePeople({ value, onChange, found, onSearch, suggestedOnly = false }: PeopleState, refs: PeopleRefs) {
  const t = useT()
  const [text, setText] = useState('')
  const [said, say] = useState('')
  const suggestions = useSuggestions(text, found, value)
  const search = useDebouncedCallback((query: string) => (query === '' ? undefined : onSearch?.(query)), SEARCH_MS)

  const focusChip = (at: number) => (refs.chips.current[at] ?? refs.input.current)?.focus()

  const type = (next: string) => {
    setText(next)
    suggestions.reset()
    search(next.trim())
  }
  const entryOf = (typed: string) => exactEntry(typed, suggestions.matching) ?? typedEntry(typed, suggestedOnly)
  const take = (entries: readonly PersonEntry[], rest = '', from: readonly PersonEntry[] = value) => {
    const next = added(from, entries)
    type([...next.left, rest].filter(Boolean).join(', '))
    if (next.people.length === from.length && from === value) return
    onChange(next.people)
    say(next.people.length > from.length ? t('plugin.people.added', { name: next.people.slice(from.length).map((person) => person.title).join(', ') }) : '')
  }
  const commit = (chosen?: PersonEntry) => {
    const typed = text.trim()
    if (chosen) take([chosen])
    else if (typed !== '') take([entryOf(typed)])
  }
  const remove = (at: number) => {
    const gone = value[at]
    if (!gone) return
    onChange(value.filter((_, index) => index !== at))
    say(t('plugin.people.removed', { name: gone.title }))
  }
  const edit = (at: number) => {
    const held = value[at]
    if (!held) return
    const typed = text.trim()
    const others = value.filter((_, index) => index !== at)
    onChange(typed === '' ? others : added(others, [entryOf(typed)]).people)
    type(held.description || held.title)
    refs.input.current?.focus()
  }
  const change = (next: string) => {
    const { done, rest } = splitEntries(next)
    if (done.length === 0) type(next)
    else take(done.map(entryOf), rest)
  }
  const paste = (event: ClipboardEvent<HTMLInputElement>) => {
    const pasted = event.clipboardData.getData('text/plain')
    if (splitEntries(pasted).done.length === 0) return
    event.preventDefault()
    take(allEntries(`${text},${pasted}`).map(entryOf))
  }
  const keys = { commit, remove, edit, focusChip, suggestions, text, chosen: value.length }
  return { text, said, suggestions, change, paste, commit, remove, edit, focusChip, keyDown: (event: KeyboardEvent<HTMLInputElement>) => inputKeys(event, keys) }
}

type Keys = {
  commit: (chosen?: PersonEntry) => void
  remove: (at: number) => void
  focusChip: (at: number) => void
  suggestions: ReturnType<typeof useSuggestions>
  text: string
  chosen: number
}

function arrowsAndEscape(event: KeyboardEvent<HTMLInputElement>, { suggestions }: Keys): boolean {
  const step = vertical(event.key)
  if (step !== 0) {
    if (suggestions.matching.length === 0) return false
    suggestions.step(step)
  } else if (event.key === 'Escape' && suggestions.shown.length > 0) {
    event.stopPropagation()
    suggestions.close()
  } else return false
  event.preventDefault()
  return true
}

function inputKeys(event: KeyboardEvent<HTMLInputElement>, keys: Keys) {
  if (event.nativeEvent.isComposing || arrowsAndEscape(event, keys)) return
  const { commit, remove, focusChip, suggestions, text, chosen } = keys
  const field = event.currentTarget
  const atStart = field.selectionStart === 0 && field.selectionEnd === 0
  if (event.key === 'Enter' && (event.metaKey || event.ctrlKey)) commit()
  else if ((event.key === 'Enter' || (event.key === 'Tab' && !event.shiftKey)) && text.trim() !== '') {
    event.preventDefault()
    commit(event.key === 'Tab' && !suggestions.isWalked && mayBeAddress(text) ? undefined : suggestions.highlighted)
  } else if (event.key === 'Backspace' && text === '' && chosen > 0) {
    event.preventDefault()
    remove(chosen - 1)
  } else if (event.key === 'ArrowLeft' && atStart && chosen > 0) {
    event.preventDefault()
    focusChip(chosen - 1)
  }
}
