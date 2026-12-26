import { useState, type FormEvent } from 'react'
import { useT } from '@/i18n'

type FieldFault = 'required' | 'number' | 'email' | 'url' | 'min' | 'max' | 'short' | 'long' | 'format'
type Field = HTMLInputElement | HTMLTextAreaElement
type Fault = { reason: FieldFault; limit?: string }

const attribute = (field: Field, name: string) => field.getAttribute(name) ?? undefined

function faultOf(field: Field): Fault {
  const { validity } = field
  if (validity.valueMissing) return { reason: 'required' }
  if (validity.badInput) return { reason: 'number' }
  if (validity.typeMismatch) return { reason: attribute(field, 'type') === 'url' ? 'url' : 'email' }
  if (validity.rangeUnderflow) return { reason: 'min', limit: attribute(field, 'min') }
  if (validity.rangeOverflow) return { reason: 'max', limit: attribute(field, 'max') }
  if (validity.tooShort) return { reason: 'short', limit: attribute(field, 'minlength') }
  if (validity.tooLong) return { reason: 'long', limit: attribute(field, 'maxlength') }
  return { reason: 'format' }
}

const isFirstFault = (field: Field) =>
  Array.from(field.form?.elements ?? []).find((element) => (element instanceof HTMLInputElement || element instanceof HTMLTextAreaElement) && !element.validity.valid) === field

export function useFieldCheck() {
  const [fault, setFault] = useState<Fault | null>(null)
  const t = useT()
  return {
    fault: fault ? t(`field.invalid.${fault.reason}`, { limit: fault.limit ?? '' }) : null,
    onInvalid: (event: FormEvent<Field>) => {
      event.preventDefault()
      setFault(faultOf(event.currentTarget))
      if (isFirstFault(event.currentTarget)) event.currentTarget.focus()
    },
    onInput: () => setFault(null),
  }
}
