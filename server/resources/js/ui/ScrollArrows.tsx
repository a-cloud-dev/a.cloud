import { ChevronLeftIcon, ChevronRightIcon } from 'lucide-react'
import { IconButton } from './Button'
import { cn } from './shadcn/utils'

const PLACE = 'absolute top-1/2 -translate-y-1/2 rounded-full border border-border bg-background shadow-md'

type Props = { reach: { back: boolean; forward: boolean }; back: string; forward: string; onScroll: (direction: -1 | 1) => void; pointerOnly?: boolean }

export function ScrollArrows({ reach, back, forward, onScroll, pointerOnly = false }: Props) {
  const own = cn(PLACE, pointerOnly && 'pointer-coarse:hidden')
  const tabIndex = pointerOnly ? -1 : undefined
  return (
    <>
      {reach.back ? (
        <div className={cn(own, 'left-2')}>
          <IconButton icon={ChevronLeftIcon} label={back} tip={false} tabIndex={tabIndex} onClick={() => onScroll(-1)} />
        </div>
      ) : null}
      {reach.forward ? (
        <div className={cn(own, 'right-2')}>
          <IconButton icon={ChevronRightIcon} label={forward} tip={false} tabIndex={tabIndex} onClick={() => onScroll(1)} />
        </div>
      ) : null}
    </>
  )
}
