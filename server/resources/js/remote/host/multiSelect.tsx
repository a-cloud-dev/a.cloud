import { use, useState } from 'react'
import { MultiSelectDialog } from '@/ui/kit/MultiSelectDialog'
import { MultiSelectField } from '@/ui/kit/MultiSelectField'
import { useSent } from './draft.ts'
import { leadOf } from './optionLead.tsx'
import type { PartProps } from './part.ts'
import { InProperty } from './property.ts'

type Chosen = { values: string[]; some: string[] }

const without = (all: readonly string[], one: string): string[] => all.filter((each) => each !== one)

export function RemoteMultiSelect({ session, node }: PartProps<'MultiSelectField'>) {
  const { id, props, events } = node
  const inProperty = use(InProperty)
  const [dismissed, setDismissed] = useState<number | null>(null)
  const [{ values, some }, change] = useSent<Chosen>(session, { values: props.values, some: props.some ?? [] }, () => null, 'choice')
  const isDisabled = props.disabled || !(events.includes('change') || events.includes('turn'))
  const turn = (value: string, on: boolean) => {
    if (isDisabled) return
    const next = { values: on ? [...without(values, value), value] : without(values, value), some: without(some, value) }
    const turned = events.includes('turn') ? session.emit(id, 'turn', { value, on }) : undefined
    change(next, events.includes('change') ? session.emit(id, 'change', next.values) : turned)
  }
  const shared = {
    label: props.label,
    options: props.options.map((option) => ({ id: option.value, label: option.label, lead: leadOf(session, option) })),
    value: values,
    some,
    onToggle: turn,
    onCreate: events.includes('create') ? (name: string) => void session.emit(id, 'create', name) : undefined,
  }
  if (props.open === undefined) return <MultiSelectField {...shared} compact={props.compact} autoFocus={props.autoFocus} disabled={isDisabled} hideLabel={inProperty} plain={inProperty} />
  if (!props.open || (dismissed !== null && session.sequence() <= dismissed)) return null
  const close = () => {
    if (events.includes('close')) session.emit(id, 'close', null)
    setDismissed(session.sequence())
  }
  return <MultiSelectDialog {...shared} onClose={close} />
}
