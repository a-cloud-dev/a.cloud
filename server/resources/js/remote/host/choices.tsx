import { use } from 'react'
import { SelectField } from '@/ui/Fields'
import { Combobox } from '@/ui/kit/Combobox'
import { Select } from '@/ui/kit/Select'
import { useDraft } from './draft.ts'
import { leadOf } from './optionLead.tsx'
import type { PartProps } from './part.ts'
import { InProperty } from './property.ts'

const SEARCH_WIDTH = 240

export function RemoteSelect({ session, node }: PartProps<'Select'>) {
  const { id, props, events } = node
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
    return <Combobox label={props.label} value={value} options={options} onChange={change} lead={leadOf(session, current)} disabled={disabled} variant={inProperty ? 'plain' : 'outlined'} labelled={!inProperty && !props.compact} width={props.compact ? SEARCH_WIDTH : '100%'} />
  }
  if (inProperty || props.compact) {
    const options = props.options.map((option) => ({ value: option.value, label: option.label, icon: leadOf(session, option) }))
    return <Select label={props.label} value={value} options={options} onChange={change} disabled={disabled} property={inProperty} pill={!inProperty} tooltip={false} />
  }
  return (
    <SelectField fit={props.fit} label={props.label} value={value} disabled={props.disabled} onChange={(event) => change(event.target.value)}>
      {props.options.map((option) => (
        <option key={option.value} value={option.value}>
          {leadOf(session, option)} {option.label}
        </option>
      ))}
    </SelectField>
  )
}
