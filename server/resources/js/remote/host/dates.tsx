import type { Mark } from '@a-cloud/ui/marks'
import { formatMoment } from '@a-cloud/ui/moment'
import { useStoredLocale } from '@/i18n/locale'
import { Text } from '@/ui/Text'

type Props = Omit<Extract<Mark, { kind: 'date' }>, 'kind'> & { size?: 'small' | 'normal' }

export function DateMark({ value, show, tone, struck, size }: Props) {
  const locale = useStoredLocale()
  return (
    <Text size={size} tone={tone} struck={struck} truncate>
      <time dateTime={typeof value === 'number' ? new Date(value * 1000).toISOString() : value}>{formatMoment(value, show ?? 'date', locale)}</time>
    </Text>
  )
}
