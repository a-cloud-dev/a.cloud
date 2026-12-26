import { useLocale } from '@/i18n'
import { Chart } from '@/ui/chart/Chart'
import { sends, type PartProps } from './part.ts'

const DAY_MS = 86_400_000

export default function RemoteChart({ session, node }: PartProps<'Chart'>) {
  const { props } = node
  const locale = useLocale()
  const number = new Intl.NumberFormat(locale, { maximumFractionDigits: 2 })
  const days = props.x.kind === 'days' ? props.x.values.map((value) => new Date(`${value}T00:00:00Z`)) : undefined
  const short = new Intl.DateTimeFormat(locale, { day: 'numeric', month: 'short', timeZone: 'UTC' })
  const long = new Intl.DateTimeFormat(locale, { weekday: 'short', day: 'numeric', month: 'short', year: 'numeric', timeZone: 'UTC' })
  const x = {
    title: props.x.label,
    labels: days ? days.map((day) => long.format(day)) : props.x.values,
    ticks: days?.map((day) => short.format(day)),
    days: days?.map((day) => day.getTime() / DAY_MS),
    dayName: (day: number) => short.format(day * DAY_MS),
    notes: props.x.notes,
    signals: props.x.kind === 'words' ? props.x.signals : undefined,
  }
  return <Chart {...props} x={x} format={(value) => number.format(value)} onPress={sends(session, node)('press', (pressed: { series: string; at: number }) => pressed)} />
}
