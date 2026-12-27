import { useEffect, useState, type ReactNode, type RefObject } from 'react'
import { Popover } from '@/ui/Popover'
import { Drawer } from '@/ui/Drawer'
import { useIsPhone } from '@/ui/hooks/useMediaQuery'
import { later } from '@/ui/timers'
import { CARD_WIDTH, cardSpot, type CardSpot } from '@/ui/schedule/cardSpot'

type Props = { label: string; area: RefObject<HTMLElement | null>; subject: string | null; onAway: () => void; children: ReactNode }

const DRAFT = '[data-draft]'

function holds(rest: HTMLElement, key: string): boolean {
  return rest.dataset.rest?.includes(JSON.stringify(key)) === true
}

function subjectIn(area: HTMLElement, key: string | null): Element | null {
  if (key === null) return area.querySelector(DRAFT)
  return area.querySelector(`[data-occ="${CSS.escape(key)}"]`) ?? [...area.querySelectorAll<HTMLElement>('[data-rest]')].find((rest) => holds(rest, key)) ?? null
}

function spotIn(area: HTMLElement, key: string | null): CardSpot {
  const room = area.getBoundingClientRect()
  return cardSpot(subjectIn(area, key)?.getBoundingClientRect() ?? room, room)
}

const isSame = (a: CardSpot, b: CardSpot) => a.x === b.x && a.y === b.y && a.side === b.side

export function CalendarCard({ label, area, subject, onAway, children }: Props) {
  const isPhone = useIsPhone()
  const [placed, setPlaced] = useState<{ spot: CardSpot; within: HTMLElement } | null>(null)
  useEffect(() => {
    if (isPhone) return
    return later(() => {
      const within = area.current
      if (!within) return
      const spot = spotIn(within, subject)
      setPlaced((before) => (before && isSame(before.spot, spot) ? before : { spot, within }))
    }, 0)
  })
  if (isPhone) {
    return (
      <Drawer open onClose={onAway} title={label} side="bottom" className="p-4">
        {children}
      </Drawer>
    )
  }
  return (
    <Popover target={placed?.spot ?? null} side={placed?.spot.side} within={placed?.within} label={label} width={CARD_WIDTH} padding="roomy" focus="panel" onOpenChange={(isOpen) => (isOpen ? undefined : onAway())}>
      {children}
    </Popover>
  )
}
