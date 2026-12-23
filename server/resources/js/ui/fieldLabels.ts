import { createContext } from 'react'

export type FieldFault = 'required' | 'number' | 'email' | 'url' | 'min' | 'max' | 'short' | 'long' | 'format'

const FAULTS: Record<FieldFault, string> = {
  required: 'Please fill in this field.',
  number: 'Please enter a number.',
  email: 'Please enter an email address.',
  url: 'Please enter a web address.',
  min: 'At least {limit}.',
  max: 'At most {limit}.',
  short: 'At least {limit} characters.',
  long: 'At most {limit} characters.',
  format: 'Please check the format.',
}

export const FieldLabels = createContext({
  show: 'Show password',
  hide: 'Hide password',
  check: (reason: FieldFault, limit?: string): string => FAULTS[reason].replace('{limit}', limit ?? ''),
})
