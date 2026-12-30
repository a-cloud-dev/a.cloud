import { useState, type ClipboardEvent, type KeyboardEvent, type RefObject } from 'react'
import { useT } from '@/i18n'
import { mayBeAddress } from '../firstOffered'
import { vertical } from '../keys'
import { useDebouncedCallback } from '../hooks/debounce'
import { added, allEntries, exactEntry, splitEntries, typedEntry, type PersonEntry } from './entries'
import { useSuggestions, type Found } from './useSuggestions'

const SEARCH_MS = 200

const reasonOf = ({ title, blocked = '' }: PersonEntry) => `${title}: ${blocked}`

export type PeopleState = {
  value: readonly PersonEntry[]
  onChange: (people: PersonEntry[]) => void
  found?: Found
  onSearch?: (query: string) => void
  suggestedOnly?: boolean
  most?: number
}

type PeopleRefs = { input: RefObject<HTMLInputElement | null>; chips: RefObject<(HTMLElement | null)[]> }

export function usePeople({ value, onChange, found, onSearch, suggestedOnly = false, most }: PeopleState, refs: PeopleRefs) {
  const t = useT()
  const [text, setText] = useState('')
  const [said, say] = useState('')
  const suggestions = useSuggestions(text, found, value)
  const isOne = most === 1
  const search = useDebouncedCallback((query: string) => (query === '' ? undefined : onSearch?.(query)), SEARCH_MS)

  const focusChip = (at: number) => (refs.chips.current[at] ?? refs.input.current)?.focus()

  const type = (next: string) => {
    setText(next)
    suggestions.reset()
    search(next.trim())
  }
  const entryOf = (typed: string) => exactEntry(typed, suggestions.matching) ?? typedEntry(typed, suggestedOnly)
  const take = (entries: readonly PersonEntry[], rest = '', from: readonly PersonEntry[] = value) => {
    const barred = entries.filter((entry) => entry.blocked !== undefined)
    const next = added(from, entries.filter((entry) => entry.blocked === undefined && !(isOne && entry.invalid)), most)
    type([...next.left, ...barred.map((entry) => entry.title), rest].filter(Boolean).join(', '))
    if (barred.length > 0) say(barred.map(reasonOf).join('. '))
    const fresh = next.people.filter((person) => !from.includes(person))
    if (fresh.length === 0 && from === value) return
    onChange(next.people)
    say(fresh.length > 0 ? t('plugin.people.added', { name: fresh.map((person) => person.title).join(', ') }) : '')
  }
  const commit = (chosen?: PersonEntry) => {
    const typed = text.trim()
    const wanted = chosen ?? (typed === '' ? undefined : entryOf(typed))
    if (wanted?.blocked !== undefined) say(reasonOf(wanted))
    else if (wanted) take([wanted])
  }
  const leave = () => {
    if (isOne && value.length > 0) {
      if (text !== '') type('')
    } else commit()
    suggestions.close()
  }
  const offer = () => {
    if (!isOne || text.trim() !== '') return
    suggestions.offer()
    onSearch?.('')
  }
  const begin = () => {
    refs.input.current?.focus()
    offer()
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
    if (isOne) return begin()
    const typed = text.trim()
    const others = value.filter((_, index) => index !== at)
    const own = typed === '' ? undefined : entryOf(typed)
    if (own?.blocked !== undefined) return say(reasonOf(own))
    onChange(own ? added(others, [own]).people : others)
    type(held.description || held.title)
    refs.input.current?.focus()
  }
  const change = (next: string) => {
    const { done, rest } = splitEntries(next)
    if (done.length === 0) {
      type(next)
      if (next.trim() === '') offer()
    }
    else take(done.map(entryOf), rest)
  }
  const paste = (event: ClipboardEvent<HTMLInputElement>) => {
    const pasted = event.clipboardData.getData('text/plain')
    if (splitEntries(pasted).done.length === 0) return
    event.preventDefault()
    take(allEntries(`${text},${pasted}`).map(entryOf))
  }
  const keys = { offer, commit, remove, edit, focusChip, suggestions, text, isOne, chosen: value.length }
  return { text, said, suggestions, change, paste, begin, commit, leave, offer, remove, edit, focusChip, keyDown: (event: KeyboardEvent<HTMLInputElement>) => inputKeys(event, keys) }
}

type Keys = {
  offer: () => void
  commit: (chosen?: PersonEntry) => void
  remove: (at: number) => void
  focusChip: (at: number) => void
  suggestions: ReturnType<typeof useSuggestions>
  text: string
  isOne: boolean
  chosen: number
}

function arrowsAndEscape(event: KeyboardEvent<HTMLInputElement>, { suggestions, offer, text }: Keys): boolean {
  const step = vertical(event.key)
  if (step !== 0) {
    if (suggestions.shown.length === 0 && text === '') offer()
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
  const { commit, remove, focusChip, suggestions, text, isOne, chosen } = keys
  const field = event.currentTarget
  const atStart = field.selectionStart === 0 && field.selectionEnd === 0
  if (event.key === 'Enter' && (event.metaKey || event.ctrlKey)) commit()
  else if ((event.key === 'Enter' || (event.key === 'Tab' && !event.shiftKey && suggestions.highlighted?.blocked === undefined)) && (text.trim() !== '' || suggestions.isWalked)) {
    event.preventDefault()
    commit(event.key === 'Tab' && !suggestions.isWalked && mayBeAddress(text) ? undefined : suggestions.highlighted)
  } else if (event.key === 'Backspace' && text === '' && chosen > 0) {
    event.preventDefault()
    if (!(isOne && event.repeat)) remove(chosen - 1)
  } else if (event.key === 'ArrowLeft' && atStart && chosen > 0) {
    event.preventDefault()
    focusChip(chosen - 1)
  }
}
