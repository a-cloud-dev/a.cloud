import { useState, type ChangeEvent, type FocusEvent, type KeyboardEvent } from 'react'
import { useWritten } from './useWritten'

type Own = { text: string; seen: string; round: number; start: string | null; isWritten: boolean }

const followed = (own: Own, value: string): Own => {
  if (own.start !== null || own.seen === value) return own
  return own.text === value ? { ...own, seen: value } : { ...own, text: value, seen: value, round: own.round + 1 }
}

export function useOwnText(value: string) {
  const [own, setOwn] = useState<Own | null>(null)
  const held = own ?? { text: value, seen: value, round: 0, start: null, isWritten: false }
  const next = followed(held, value)
  if (own === null || next !== own) setOwn(next)
  useWritten(next.isWritten)
  return {
    text: next.text,
    round: next.round,
    start: next.start ?? next.text,
    enter: (start: string) => setOwn({ ...next, start: next.start ?? start }),
    write: (text: string) => setOwn({ ...next, isWritten: text !== (next.start ?? next.text) }),
    stay: (text: string) => setOwn({ ...next, text, start: text, seen: value, isWritten: false }),
    leave: (text: string, isCommitted: boolean) => setOwn({ ...next, text, start: null, seen: isCommitted ? value : next.seen, isWritten: false }),
  }
}

export type Moving = (field: HTMLElement, back: boolean) => boolean

type Committing = { value: string; multiline?: boolean; onCommit: (text: string) => void; onEnter?: Moving }

const fieldOf = (target: EventTarget): HTMLInputElement | HTMLTextAreaElement | null => (target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement ? target : null)

export function useCommitting({ value, multiline, onCommit, onEnter }: Committing) {
  const kept = useOwnText(value)
  return {
    round: kept.round,
    defaultValue: kept.text,
    onFocus: (event: FocusEvent<HTMLElement>) => {
      const field = fieldOf(event.target)
      if (field) kept.enter(field.value)
    },
    onChange: (event: ChangeEvent<HTMLInputElement | HTMLTextAreaElement>) => kept.write(event.target.value),
    onBlur: (event: FocusEvent<HTMLElement>) => {
      const field = fieldOf(event.target)
      if (!field) return
      const isCommitted = field.value !== kept.start
      kept.leave(field.value, isCommitted)
      if (isCommitted) onCommit(field.value)
    },
    onKeyDown: (event: KeyboardEvent<HTMLElement>) => {
      const field = fieldOf(event.target)
      if (!field) return
      if (event.key === 'Escape') {
        event.preventDefault()
        event.stopPropagation()
        field.value = kept.start
        field.blur()
      } else if (event.key === 'Enter' && (!multiline || event.metaKey || event.ctrlKey)) {
        event.preventDefault()
        if (!onEnter) field.blur()
        else if (!onEnter(field, event.shiftKey) && field.value !== kept.start) {
          kept.stay(field.value)
          onCommit(field.value)
        }
      }
    },
  }
}
