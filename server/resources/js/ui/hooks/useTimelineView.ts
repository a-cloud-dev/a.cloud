import { useEffect, useLayoutEffect, useRef, useState, type UIEvent } from 'react'
import { useElementSize } from './useElementSize'

const LEAD = 0.25

export function useTimelineView(from: number, dayWidth: number, today: number, column: number) {
  const ref = useRef<HTMLDivElement>(null)
  const { width, height } = useElementSize(ref)
  const [scroll, setScroll] = useState({ left: 0, top: 0 })
  const before = useRef<{ from: number; dayWidth: number } | null>(null)
  const measured = width > 0

  useLayoutEffect(() => {
    const element = ref.current
    if (!element || !measured) return
    const held = before.current
    before.current = { from, dayWidth }
    if (held && held.dayWidth === dayWidth) element.scrollLeft += (held.from - from) * dayWidth
    else element.scrollLeft = (today - from) * dayWidth - (element.clientWidth - column) * LEAD
  }, [from, dayWidth, today, column, measured])

  const onScroll = (event: UIEvent<HTMLElement>) => setScroll({ left: event.currentTarget.scrollLeft, top: event.currentTarget.scrollTop })
  const showDay = (day: number) => {
    const element = ref.current
    if (element) element.scrollTo({ left: (day - from) * dayWidth - (element.clientWidth - column) * LEAD, behavior: 'smooth' })
  }

  return { ref, width, height, ...scroll, onScroll, showDay }
}

export function useFocusRequest(holder: { current: HTMLElement | null }, request: string | null, done: () => void) {
  useEffect(() => {
    if (request === null) return
    const target = [...(holder.current?.querySelectorAll<HTMLElement>('[data-focus]') ?? [])].find((each) => each.dataset.focus === request)
    if (!target) return
    target.focus()
    target.scrollIntoView({ block: 'nearest', inline: 'nearest' })
    done()
  })
}
