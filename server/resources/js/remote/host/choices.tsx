import { use, type ReactElement } from 'react'
import type { PropsOf } from '@a-cloud/ui/contract'
import { useLocale, useT } from '@/i18n'
import { SelectField } from '@/ui/Fields'
import { Combobox } from '@/ui/kit/Combobox'
import { DateField } from '@/ui/kit/DateField'
import { Dot } from '@/ui/kit/Dot'
import { MultiSelectField } from '@/ui/kit/MultiSelectField'
import { Select } from '@/ui/kit/Select'
import { formatTimeText, parseTimeText } from '@/ui/kit/dateText'
import { TimeField } from '@/ui/kit/TimeField'
import { useDraft } from './draft.ts'
import { MarkView } from './marks.tsx'
import { InProperty } from './property.ts'
import type { Session } from './session.ts'

type Bound<K extends 'Select' | 'MultiSelectField' | 'DateField' | 'TimeField'> = { session: Session; id: number; props: PropsOf<K>; events: readonly string[] }
type Option = PropsOf<'Select'>['options'][number]

const SEARCH_WIDTH = 240

function leadOf(session: Session, option: Option | undefined): ReactElement | undefined {
  if (!option?.signal && !option?.mark) return undefined
  return (
    <span className="inline-flex shrink-0 items-center gap-1">
      {option.signal ? <Dot signal={option.signal} /> : null}
      {option.mark ? <MarkView session={session} mark={option.mark} links={false} /> : null}
    </span>
  )
}

export function RemoteSelect({ session, id, props, events }: Bound<'Select'>) {
  const inProperty = use(InProperty)
  const listens = events.includes('change')
  const [value, change] = useDraft(session, id, props.value, listens)
  const disabled = props.disabled || !listens
  const current = props.options.find((option) => option.value === value)
  if (props.search) {
    const options = props.options.map((option) => ({
      value: option.value,
      text: option.label,
      label: (
        <>
          {leadOf(session, option)}
          {option.label}
        </>
      ),
    }))
    return <Combobox label={props.label} value={value} options={options} onChange={change} lead={leadOf(session, current)} disabled={disabled} variant={inProperty ? 'plain' : 'outlined'} labelled={!inProperty} width={inProperty ? '100%' : SEARCH_WIDTH} />
  }
  if (inProperty || props.compact) {
    const options = props.options.map((option) => ({ value: option.value, label: option.label, icon: leadOf(session, option) }))
    return <Select label={props.label} value={value} options={options} onChange={change} disabled={disabled} property={inProperty} pill={!inProperty} tooltip={false} />
  }
  return (
    <SelectField label={props.label} value={value} disabled={props.disabled} onChange={(event) => change(event.target.value)}>
      {props.options.map((option) => (
        <option key={option.value} value={option.value}>
          {leadOf(session, option)} {option.label}
        </option>
      ))}
    </SelectField>
  )
}

export function RemoteMultiSelect({ session, id, props, events }: Bound<'MultiSelectField'>) {
  const inProperty = use(InProperty)
  const listens = events.includes('change')
  const [values, change] = useDraft(session, id, props.values, listens)
  const options = props.options.map((option) => ({ id: option.value, label: option.label, lead: leadOf(session, option) }))
  return <MultiSelectField label={props.label} options={options} value={values} onChange={change} disabled={props.disabled || !listens} hideLabel={inProperty} plain={inProperty} />
}

export function RemoteDateField({ session, id, props, events }: Bound<'DateField'>) {
  const t = useT()
  const locale = useLocale()
  const inProperty = use(InProperty)
  const listens = events.includes('change')
  const [value, change] = useDraft(session, id, props.value, listens)
  return (
    <DateField
      plain={inProperty}
      placeholder={'\u2014'}
      locale={locale}
      label={props.label}
      value={value === '' ? null : value}
      onChange={(iso) => change(iso ?? '')}
      openLabel={t('plugin.date.open')}
      min={props.min === '' ? undefined : props.min}
      error={props.error}
      disabled={props.disabled || !listens}
    />
  )
}

export function RemoteTimeField({ session, id, props, events }: Bound<'TimeField'>) {
  const inProperty = use(InProperty)
  const listens = events.includes('change')
  const [value, change] = useDraft(session, id, props.value, listens)
  return (
    <TimeField
      label={props.label}
      hideLabel={inProperty}
      value={value === '' ? null : parseTimeText(value)}
      onChange={(minutes) => change(formatTimeText(minutes))}
      onClear={() => change('')}
      error={props.error}
      disabled={props.disabled || !listens}
    />
  )
}
