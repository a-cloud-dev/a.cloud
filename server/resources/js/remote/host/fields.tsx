import { use } from 'react'
import type { PropsOf } from '@a-cloud/ui/contract'
import { CommitInput } from '@/ui/CommitInput'
import { useCommitting } from '@/ui/hooks/useCommitting'
import { Checkbox, TextareaField, TextField } from '@/ui/Fields'
import { useDraft } from './draft.ts'
import { InProperty } from './property.ts'
import type { Session } from './session.ts'

type Bound<K extends 'TextField' | 'Checkbox'> = { session: Session; id: number; props: PropsOf<K>; events: readonly string[] }

export function RemoteTextField({ session, id, props, events }: Bound<'TextField'>) {
  const inProperty = use(InProperty)
  const changes = events.includes('change')
  const commits = events.includes('commit')
  const [value, change] = useDraft(session, id, props.value, changes || commits, commits ? 'commit' : 'change', commits ? 'committed' : 'typed')
  const commit = (next: string) => {
    if (commits && changes) void session.emit(id, 'change', next)
    change(next)
  }
  const { round, ...committing } = useCommitting({ value, multiline: props.multiline, onCommit: commit })
  if (inProperty) {
    return (
      <div className="flex w-full min-w-0 flex-col gap-1">
        <CommitInput label={props.label} value={value} onCommit={commit} readOnly={!changes && !commits} disabled={props.disabled} multiline={props.multiline} placeholder={props.placeholder} maxLength={props.maxLength} autoFocus={props.autoFocus} />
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
  const held = commits ? committing : { value }
  const key = commits ? round : undefined
  return props.multiline ? (
    <TextareaField key={key} {...shared} {...held} rows={6} onChange={commits ? undefined : (event) => change(event.target.value)} />
  ) : (
    <TextField key={key} {...shared} {...held} line={props.variant === 'line'} autoComplete="off" onChange={commits ? undefined : (event) => change(event.target.value)} />
  )
}

export function RemoteCheckbox({ session, id, props, events }: Bound<'Checkbox'>) {
  const [checked, change] = useDraft(session, id, props.checked, events.includes('change'))
  return <Checkbox label={props.label} checked={checked} disabled={props.disabled} onChange={(event) => change(event.currentTarget.checked)} />
}
