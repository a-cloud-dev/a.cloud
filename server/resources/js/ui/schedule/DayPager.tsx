import { ChevronLeftIcon, ChevronRightIcon } from 'lucide-react'
import { IconButton } from '../Button'

type Props = { title: string; earlier: string; later: string; onEarlier: () => void; onLater: () => void }

export function DayPager({ title, earlier, later, onEarlier, onLater }: Props) {
  return (
    <div data-slot="day-pager" className="flex shrink-0 items-center justify-between gap-2">
      <IconButton icon={ChevronLeftIcon} label={earlier} onClick={onEarlier} />
      <span className="truncate text-sm font-medium">{title}</span>
      <IconButton icon={ChevronRightIcon} label={later} onClick={onLater} />
    </div>
  )
}
