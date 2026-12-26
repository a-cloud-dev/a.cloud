import type { ChangeEvent, FocusEvent, KeyboardEvent } from 'react'
import { useOwnText } from './useOwnText'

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
