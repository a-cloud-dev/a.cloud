import type { FocusEvent, KeyboardEvent } from 'react'
import { InlineInput } from './kit/InlineInput'

type Committing = { value: string; multiline?: boolean; onCommit: (text: string) => void }

const fieldOf = (target: EventTarget): HTMLInputElement | HTMLTextAreaElement | null => (target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement ? target : null)

export function commitHandlers({ value, multiline, onCommit }: Committing) {
  return {
    onBlur: (event: FocusEvent<HTMLElement>) => {
      const field = fieldOf(event.target)
      if (field && field.value !== value) onCommit(field.value)
    },
    onKeyDown: (event: KeyboardEvent<HTMLElement>) => {
      const field = fieldOf(event.target)
      if (!field) return
      if (event.key === 'Escape') {
        event.preventDefault()
        event.stopPropagation()
        field.value = value
        field.blur()
      } else if (event.key === 'Enter' && (!multiline || event.metaKey || event.ctrlKey)) {
        event.preventDefault()
        field.blur()
      }
    },
  }
}

type Props = {
  label: string
  value: string
  onCommit: (text: string) => void
  readOnly?: boolean
  disabled?: boolean
  multiline?: boolean
  wrap?: boolean
  placeholder?: string
  variant?: 'plain' | 'title'
  autoFocus?: boolean
  type?: 'text' | 'email' | 'tel' | 'url'
  maxLength?: number
  align?: 'left' | 'right'
  className?: string
}

export function CommitInput({ label, value, onCommit, readOnly, disabled, multiline, wrap, placeholder = '\u2014', variant = 'plain', autoFocus, type, maxLength, align, className }: Props) {
  return (
    <InlineInput
      variant={variant}
      align={align}
      className={className}
      width="100%"
      label={label}
      placeholder={placeholder}
      defaultValue={value}
      key={value}
      readOnly={readOnly}
      disabled={disabled}
      multiline={multiline || wrap}
      autoFocus={autoFocus}
      inputProps={type || maxLength ? { type, maxLength } : undefined}
      {...commitHandlers({ value, multiline: multiline && !wrap, onCommit })}
    />
  )
}
