import type { ComponentProps } from 'react'
import { useT } from '@/i18n'
import { TextField } from './Fields'

const MOST = 100

type Props = ComponentProps<typeof TextField> & { from?: string | null }

export function DeliveredField({ from = null, disabled, helper, ...rest }: Props) {
  const t = useT()
  const origin = from === null ? helper : from === '' ? t('person.fromSignOn') : t('person.from', { provider: from })
  return <TextField maxLength={MOST} autoComplete="off" {...rest} disabled={disabled === true || from !== null} helper={origin} />
}
