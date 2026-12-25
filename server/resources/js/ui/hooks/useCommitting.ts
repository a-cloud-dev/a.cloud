import { useState, type FocusEvent, type KeyboardEvent } from 'react'

type Own = { text: string; seen: string; round: number; start: string | null }

const followed = (own: Own, value: string): Own => {
  if (own.start !== null || own.seen === value) return own
  return own.text === value ? { ...own, seen: value } : { ...own, text: value, seen: value, round: own.round + 1 }
}

export function useOwnText(value: string) {
  const [own, setOwn] = useState<Own | null>(null)
  const held = own ?? { text: value, seen: value, round: 0, start: null }
  const next = followed(held, value)
  if (own === null || next !== own) setOwn(next)
  return {
    text: next.text,
    round: next.round,
    start: next.start ?? next.text,
    enter: (start: string) => setOwn({ ...next, start: next.start ?? start }),
    leave: (text: string, isCommitted: boolean) => setOwn({ ...next, text, start: null, seen: isCommitted ? value : next.seen }),
  }
}

type Committing = { value: string; multiline?: boolean; onCommit: (text: string) => void }

const fieldOf = (target: EventTarget): HTMLInputElement | HTMLTextAreaElement | null => (target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement ? target : null)

export function useCommitting({ value, multiline, onCommit }: Committing) {
  const kept = useOwnText(value)
  return {
    round: kept.round,
    defaultValue: kept.text,
    onFocus: (event: FocusEvent<HTMLElement>) => {
      const field = fieldOf(event.target)
      if (field) kept.enter(field.value)
    },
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
        field.blur()
      }
    },
  }
}
