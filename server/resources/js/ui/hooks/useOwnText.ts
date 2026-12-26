import { useState } from 'react'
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
