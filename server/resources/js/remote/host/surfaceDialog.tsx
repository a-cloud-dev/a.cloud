import { useState, type FormEvent } from 'react'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Dialog, DialogActions } from '@/ui/Dialog'
import { Checkbox, SelectField, TextareaField, TextField } from '@/ui/Fields'
import { DateField } from '@/ui/kit/DateField'
import { formatTimeText, parseTimeText } from '@/ui/kit/dateText'
import { TimeField } from '@/ui/kit/TimeField'
import { LINES_TOUCH } from '@/ui/lineField'
import { cn } from '@/ui/cn'
import type { DialogAsked, FieldAsked } from '../surface/protocol.ts'

type Value = string | boolean

const startOf = (field: FieldAsked): Value => {
  if (field.kind === 'checkbox') return field.value === true
  if (field.kind === 'select') return String(field.value ?? field.options?.[0]?.value ?? '')
  return field.value === undefined ? '' : String(field.value)
}

const answerOf = (field: FieldAsked, value: Value) => (field.kind === 'number' ? (value === '' ? null : Number(value)) : value)

type FieldProps = { field: FieldAsked; value: Value; error: string | undefined; change: (value: Value) => void }

function AskedField({ field, value, error, change }: FieldProps) {
  const { label, required, maxLength } = field
  const text = String(value)
  switch (field.kind) {
    case 'checkbox':
      return <Checkbox label={label} checked={value === true} onChange={(event) => change(event.target.checked)} />
    case 'textarea':
      return <TextareaField label={label} value={text} required={required} maxLength={maxLength} error={error} onChange={(event) => change(event.target.value)} />
    case 'select':
      return (
        <SelectField label={label} value={text} error={error} onChange={(event) => change(event.target.value)}>
          {(field.options ?? []).map((option) => (
            <option key={option.value} value={option.value}>
              {option.label}
            </option>
          ))}
        </SelectField>
      )
    case 'date':
      return <DateField label={label} value={text === '' ? null : text} error={error} onChange={(day) => change(day ?? '')} />
    case 'time':
      return <TimeField label={label} value={text === '' ? null : parseTimeText(text)} error={error} onChange={(minutes) => change(formatTimeText(minutes))} onClear={() => change('')} />
    case 'text':
    case 'number':
      return <TextField label={label} type={field.kind} value={text} required={required} maxLength={maxLength} error={error} onChange={(event) => change(event.target.value)} />
  }
}

type Props = { asked: DialogAsked; app: string; answer: (values: Record<string, unknown> | null) => void }

export function SurfaceDialog({ asked, app, answer }: Props) {
  const t = useT()
  const fields = Object.entries(asked.fields)
  const [values, setValues] = useState(() => Object.fromEntries(fields.map(([key, field]) => [key, startOf(field)])))
  const [found, setFound] = useState<Record<string, string | undefined>>({})
  const errorOf = (key: string) => (Object.hasOwn(found, key) ? found[key] : asked.errors?.[key])

  const change = (key: string, value: Value) => {
    setValues((all) => ({ ...all, [key]: value }))
    setFound((all) => ({ ...all, [key]: undefined }))
  }
  const submit = (event: FormEvent) => {
    event.preventDefault()
    const empty = fields.filter(([key, field]) => field.required && values[key] === '')
    if (empty.length > 0) return setFound(Object.fromEntries(empty.map(([key]) => [key, t('plugin.required')])))
    answer(Object.fromEntries(fields.map(([key, field]) => [key, answerOf(field, values[key] ?? '')])))
  }

  return (
    <Dialog title={asked.title} description={asked.description} note={t('plugin.from', { name: app })} onClose={() => answer(null)}>
      <form onSubmit={submit} className={cn('grid gap-3', LINES_TOUCH)}>
        {fields.map(([key, field]) => (
          <AskedField key={key} field={field} value={values[key] ?? ''} error={errorOf(key)} change={(value) => change(key, value)} />
        ))}
        <DialogActions>
          <Button onClick={() => answer(null)}>{t('common.cancel')}</Button>
          <Button type="submit" variant={asked.danger ? 'danger' : 'filled'}>
            {asked.confirm}
          </Button>
        </DialogActions>
      </form>
    </Dialog>
  )
}
