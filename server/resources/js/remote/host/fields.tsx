import { useState, useSyncExternalStore } from 'react'
import { Checkbox, SelectField, TextareaField, TextField } from '@/ui/Fields'
import type { PropsOf } from '@a-cloud/ui/contract'
import type { Json } from '@a-cloud/ui/protocol'
import type { Session } from './session.ts'

type Bound<K extends 'TextField' | 'Select' | 'Checkbox'> = { session: Session; id: number; props: PropsOf<K>; listens: boolean }

function useDraft<T extends Json>(session: Session, id: number, value: T, listens: boolean): [T, (next: T) => void] {
  const [draft, setDraft] = useState<{ value: T; seq: number } | null>(null)
  const answered = useSyncExternalStore(session.subscribe, () => draft === null || session.state().ack >= draft.seq)
  const change = (next: T) => {
    if (listens) setDraft({ value: next, seq: session.emit(id, 'change', next) })
  }
  return [answered ? value : (draft?.value ?? value), change]
}

export function RemoteTextField({ session, id, props, listens }: Bound<'TextField'>) {
  const [value, change] = useDraft(session, id, props.value, listens)
  const shared = { label: props.label, error: props.error, value, disabled: props.disabled, required: props.required, maxLength: props.maxLength }
  return props.multiline ? (
    <TextareaField {...shared} rows={6} onChange={(event) => change(event.target.value)} />
  ) : (
    <TextField {...shared} autoComplete="off" onChange={(event) => change(event.target.value)} />
  )
}

export function RemoteSelect({ session, id, props, listens }: Bound<'Select'>) {
  const [value, change] = useDraft(session, id, props.value, listens)
  return (
    <SelectField label={props.label} value={value} disabled={props.disabled} onChange={(event) => change(event.target.value)}>
      {props.options.map((option) => (
        <option key={option.value} value={option.value}>
          {option.label}
        </option>
      ))}
    </SelectField>
  )
}

export function RemoteCheckbox({ session, id, props, listens }: Bound<'Checkbox'>) {
  const [checked, change] = useDraft(session, id, props.checked, listens)
  return <Checkbox label={props.label} checked={checked} disabled={props.disabled} onChange={(event) => change(event.currentTarget.checked)} />
}
