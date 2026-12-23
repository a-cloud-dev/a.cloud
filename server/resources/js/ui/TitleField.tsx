import type { KeyboardEvent } from 'react'
import { AutoTextarea } from './AutoTextarea'
import { Button } from './Button'
import { focusNextEditable } from './hooks/focusNext'

type Props = {
  label: string
  value: string
  placeholder?: string
  readOnly?: boolean
  autoFocus?: boolean
  onChange?: (value: string) => void
  onCommit?: (value: string) => void
  mark?: string
  markLabel?: string
  onMark?: () => void
}

const FACE = 'block w-full min-w-0 px-0 py-1 text-2xl font-semibold tracking-tight break-words text-foreground'
export function TitleField({ mark, markLabel, onMark, ...props }: Props) {
  if (mark === undefined || mark === '') return <Field {...props} />
  return (
    <div className="flex min-w-0 items-start gap-2">
      {onMark ? (
        <Button variant="quiet" aria-label={markLabel} className="h-10 shrink-0 px-1.5 text-2xl" onClick={onMark}>
          {mark}
        </Button>
      ) : (
        <span className="shrink-0 py-1 text-2xl">{mark}</span>
      )}
      <Field {...props} />
    </div>
  )
}

function Field({ label, value, placeholder, readOnly = false, autoFocus, onChange, onCommit }: Omit<Props, 'mark' | 'markLabel' | 'onMark'>) {
  if (readOnly) {
    return (
      <h2 data-slot="title-field" className={`m-0 min-h-10 ${FACE}`}>
        {value}
      </h2>
    )
  }
  const onKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    if (event.key !== 'Enter' || event.nativeEvent.isComposing) return
    if (event.metaKey || event.ctrlKey) {
      event.currentTarget.blur()
      return
    }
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
