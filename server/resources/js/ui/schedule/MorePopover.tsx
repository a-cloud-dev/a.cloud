import { useT } from '@/i18n'
import { Popover } from '../Popover'
import { cn } from '../cn'
import { Dot } from '../kit/Dot'
import { RowButton } from '../kit/RowButton'
import { EntryIcon } from './chip'
import { useScheduleText } from './context'
import { compareItems, type Item } from './items'

export type MoreAsked = { day: number; items: readonly Item[]; target: HTMLElement }

type Props = {
  asked: MoreAsked | null
  onOpen: (key: string) => void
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
        {[...items].sort(compareItems).map(({ key, entry, allDay, startMs, isPast }) => {
          const title = entry.title || t('plugin.calendar.untitled')
          return (
            <li key={key}>
              <RowButton title={title} onClick={() => leave(() => onOpen(key))}>
                <Dot signal={entry.color} />
                <span className="flex-none text-muted-foreground">{allDay ? t('plugin.calendar.allDay') : fmt.timeTight(startMs)}</span>
                <span className={cn('min-w-0 truncate font-medium', isPast && 'text-muted-foreground', entry.declined && 'text-muted-foreground line-through')}><EntryIcon icon={entry.icon} className="size-3.5" />{title}</span>
              </RowButton>
            </li>
          )
        })}
      </ul>
    </Popover>
  )
}
