import { useT } from '@/i18n'
import { Popover } from '../Popover'
import { cn } from '../cn'
import { Dot } from '../kit/Dot'
import { RowButton } from '../kit/RowButton'
import { besideEntry } from './beside'
import { useScheduleText } from './context'
import { compareItems, type Item } from './items'
import type { ScheduleAnchor } from './types'

export type MoreAsked = { day: number; items: readonly Item[]; target: HTMLElement }

type Props = {
  asked: MoreAsked | null
  onOpen: (key: string, at: ScheduleAnchor) => void
  onGotoDay: (day: number) => void
  onClose: () => void
}

export function MorePopover({ asked, onOpen, onGotoDay, onClose }: Props) {
  const { fmt } = useScheduleText()
  const t = useT()
  if (!asked) return null
  const { day, items, target } = asked
  const leave = (next: () => void) => {
    onClose()
    next()
  }
  return (
    <Popover target={target} onOpenChange={(isOpen) => (isOpen ? undefined : onClose())} side="right" align="start" size="narrow" padding="list" label={fmt.dayLong(day)}>
      <RowButton className="justify-center font-semibold" onClick={() => leave(() => onGotoDay(day))}>
        {fmt.dayLong(day)}
      </RowButton>
      <ul aria-label={t('plugin.calendar.list')}>
        {[...items].sort(compareItems).map(({ key, entry, allDay, startMs }) => {
          const title = entry.title || t('plugin.calendar.untitled')
          return (
            <li key={key}>
              <RowButton title={title} onClick={() => leave(() => onOpen(key, besideEntry(key, { x: target.getBoundingClientRect().right, y: target.getBoundingClientRect().top })))}>
                <Dot signal={entry.color} />
                <span className="flex-none text-muted-foreground">{allDay ? t('plugin.calendar.allDay') : fmt.time(startMs)}</span>
                <span className={cn('min-w-0 truncate font-medium', entry.declined && 'text-muted-foreground line-through')}>{title}</span>
              </RowButton>
            </li>
          )
        })}
      </ul>
    </Popover>
  )
}
