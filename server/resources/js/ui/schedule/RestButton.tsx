import { useT } from '@/i18n'
import { RowButton } from '../kit/RowButton'
import type { DayLayout } from './dayLayout'
import { MIN_BLOCK_PX } from './geometry'
import type { MoreAsked } from './MorePopover'

type Props = { day: number; rest: DayLayout['rests'][number]; hourHeight: number; onMore: (asked: MoreAsked) => void }

export function RestButton({ day, rest, hourHeight, onMore }: Props) {
  const t = useT()
  const px = (minutes: number) => (minutes / 60) * hourHeight
  const count = rest.items.length
  return (
    <RowButton
      className="absolute box-border min-h-0 justify-center overflow-hidden bg-muted px-0 text-xs font-medium text-muted-foreground ring-1 ring-background"
      style={{ top: px(rest.startMinute), height: Math.max(MIN_BLOCK_PX, px(rest.endMinute - rest.startMinute) - 1), left: `${rest.left * 100}%`, width: `calc(${rest.width * 100}% - 3px)` }}
      aria-haspopup="dialog"
      data-rest={JSON.stringify(rest.items.map(({ key }) => key))}
      aria-label={t('plugin.calendar.more', { n: String(count) })}
      onClick={(event) => onMore({ day, items: rest.items, target: event.currentTarget })}
    >
      {`+${count}`}
    </RowButton>
  )
}
