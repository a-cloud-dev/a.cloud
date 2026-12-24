import { use } from 'react'
import type { PropsOf } from '@a-cloud/ui/contract'
import { CommitInput, commitHandlers } from '@/ui/CommitInput'
import { Checkbox, TextareaField, TextField } from '@/ui/Fields'
import { useDraft } from './draft.ts'
import { InProperty } from './property.ts'
import type { Session } from './session.ts'

type Bound<K extends 'TextField' | 'Checkbox'> = { session: Session; id: number; props: PropsOf<K>; events: readonly string[] }

export function RemoteTextField({ session, id, props, events }: Bound<'TextField'>) {
  const inProperty = use(InProperty)
  const changes = events.includes('change')
  const commits = events.includes('commit')
  const [value, change] = useDraft(session, id, props.value, changes)
  const commit = (next: string) => {
    if (changes) change(next)
    if (commits) void session.emit(id, 'commit', next)
  }
  if (inProperty) {
    return (
      <div className="flex w-full min-w-0 flex-col gap-1">
        <CommitInput label={props.label} value={props.value} onCommit={commit} readOnly={!changes && !commits} disabled={props.disabled} multiline={props.multiline} placeholder={props.placeholder} maxLength={props.maxLength} autoFocus={props.autoFocus} />
        {props.hint && !props.error ? <p className="text-xs text-muted-foreground">{props.hint}</p> : null}
        {props.error ? (
          <p role="alert" className="text-xs text-destructive">
            {props.error}
          </p>
        ) : null}
      </div>
    )
  }
  const shared = { label: props.label, error: props.error, disabled: props.disabled, required: props.required, maxLength: props.maxLength, helper: props.hint, autoFocus: props.autoFocus, placeholder: props.placeholder }
  const held = commits
    ? { key: props.value, defaultValue: props.value, ...commitHandlers({ value: props.value, multiline: props.multiline, onCommit: commit }) }
    : { value }
  return props.multiline ? (
    <TextareaField {...shared} {...held} rows={6} onChange={commits ? undefined : (event) => change(event.target.value)} />
  ) : (
    <TextField {...shared} {...held} line={props.variant === 'line'} autoComplete="off" onChange={commits ? undefined : (event) => change(event.target.value)} />
  )
}

export function RemoteCheckbox({ session, id, props, events }: Bound<'Checkbox'>) {
  const [checked, change] = useDraft(session, id, props.checked, events.includes('change'))
  return <Checkbox label={props.label} checked={checked} disabled={props.disabled} onChange={(event) => change(event.currentTarget.checked)} />
}
