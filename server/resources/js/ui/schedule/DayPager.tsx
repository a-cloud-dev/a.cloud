import { useT } from '@/i18n'
import { ChevronLeftIcon, ChevronRightIcon } from 'lucide-react'
import { IconButton } from '../Button'

type Props = { title: string; onEarlier: () => void; onLater: () => void }

export function DayPager({ title, onEarlier, onLater }: Props) {
  const t = useT()
  return (
    <div data-slot="day-pager" className="flex shrink-0 items-center justify-between gap-2">
      <IconButton icon={ChevronLeftIcon} label={t('plugin.calendar.earlier')} onClick={onEarlier} />
      <span className="truncate text-sm font-medium">{title}</span>
      <IconButton icon={ChevronRightIcon} label={t('plugin.calendar.later')} onClick={onLater} />
    </div>
  )
}
