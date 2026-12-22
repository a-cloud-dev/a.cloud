import type { ComponentProps } from 'react'
import { useLocale } from '@/i18n'
import { RichField as Field } from '@/ui/RichText'

export function RichField(props: Omit<ComponentProps<typeof Field>, 'lang'>) {
  return <Field {...props} lang={useLocale()} />
}
