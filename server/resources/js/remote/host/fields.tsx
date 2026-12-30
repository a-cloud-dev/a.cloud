import { use, type ChangeEvent } from 'react'
import { CommitInput } from '@/ui/CommitInput'
import { useCommitting } from '@/ui/hooks/useCommitting'
import { Checkbox, SecretField, TextareaField, TextField } from '@/ui/Fields'
import { useDraft } from './draft.ts'
import { InProperty } from './property.ts'
import type { PartProps } from './part.ts'

export function RemoteTextField({ session, node }: PartProps<'TextField'>) {
  const { id, props, events } = node
  const inProperty = use(InProperty)
  const changes = events.includes('change')
  const commits = events.includes('commit')
  const [value, change] = useDraft(session, id, props.value, changes || commits, commits ? 'commit' : 'change', commits ? 'committed' : 'typed')
  const commit = (next: string) => {
    if (commits && changes) void session.emit(id, 'change', next)
    change(next)
  }
  const { round, ...committing } = useCommitting({ value, multiline: props.multiline, onCommit: commit })
  if (props.secret) {
    const typed = commits ? committing : { value, onChange: (event: ChangeEvent<HTMLInputElement | HTMLTextAreaElement>) => change(event.target.value) }
    return <SecretField key={commits ? round : undefined} label={props.label} filled={inProperty} error={props.error} helper={props.hint} disabled={props.disabled} readOnly={!changes && !commits} required={props.required} maxLength={props.maxLength} placeholder={props.placeholder} autoFocus={props.autoFocus} {...typed} />
  }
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
  const held = commits ? committing : { value, onChange: (event: ChangeEvent<HTMLInputElement | HTMLTextAreaElement>) => change(event.target.value) }
  const key = commits ? round : undefined
  return props.multiline ? (
    <TextareaField key={key} {...shared} {...held} rows={6} />
  ) : (
    <TextField key={key} {...shared} {...held} line={props.variant === 'line'} autoComplete="off" />
  )
}

export function RemoteCheckbox({ session, node }: PartProps<'Checkbox'>) {
  const { id, props, events } = node
  const [checked, change] = useDraft<boolean | 'some'>(session, id, props.checked, events.includes('change'))
  return <Checkbox label={props.label} checked={checked === true} mixed={checked === 'some'} disabled={props.disabled} onChange={(event) => change(event.currentTarget.checked)} />
}
