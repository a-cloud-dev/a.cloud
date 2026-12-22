import type { KeyboardEvent } from 'react'
import { AutoTextarea } from './AutoTextarea'
import { focusNextEditable } from './hooks/focusNext'

type Props = {
  label: string
  value: string
  placeholder?: string
  readOnly?: boolean
  autoFocus?: boolean
  onChange?: (value: string) => void
  onCommit?: (value: string) => void
}

const FACE = 'block w-full min-w-0 px-0 py-1 text-2xl leading-8 font-semibold tracking-tight break-words text-foreground'
export function TitleField({ label, value, placeholder, readOnly = false, autoFocus, onChange, onCommit }: Props) {
  if (readOnly) {
    return (
      <h2 data-slot="title-field" className={`m-0 min-h-10 ${FACE}`}>
        {value}
      </h2>
    )
  }
  const onKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    if (event.key !== 'Enter' || event.nativeEvent.isComposing) return
    event.preventDefault()
    focusNextEditable(event.currentTarget)
  }
  return (
    <AutoTextarea
      key={onChange ? undefined : value}
      aria-label={label}
      placeholder={placeholder ?? label}
      autoFocus={autoFocus}
      defaultValue={onChange ? undefined : value}
      value={onChange ? value : undefined}
      onChange={onChange ? (event) => onChange(event.target.value.replaceAll('\n', ' ')) : undefined}
      onBlur={(event) => {
        const next = event.target.value.replaceAll('\n', ' ')
        if (onChange || next !== value) onCommit?.(next)
      }}
      onKeyDown={onKeyDown}
      className={FACE}
    />
  )
}
