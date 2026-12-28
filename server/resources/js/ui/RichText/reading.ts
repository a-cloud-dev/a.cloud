import { useEffectEvent, useLayoutEffect, useState, type RefObject } from 'react'
import { frame } from '../timers'
import { scrollerOf } from '../dom/showPlace'
import { isFolded, showInFolds } from './plugins/folds'

type Heading = { text: string; level: number }
type Place = { at: 'margin' | 'inside' | 'top'; width: number }

const FEWEST = 3
const COLUMN_WIDTH = 256
const NARROWEST = 200
const INSIDE_WIDTH = 1024
const READ_AT = 96
const HEADINGS = ':is(h1, h2, h3, h4, h5, h6)'

const headingsIn = (box: HTMLElement | null): HTMLElement[] => [...(box?.querySelectorAll<HTMLElement>(`.ProseMirror ${HEADINGS}`) ?? [])].filter((heading) => heading.textContent.trim() !== '')

function placeOf(box: HTMLElement, scroller: HTMLElement | null): Place {
  const own = box.getBoundingClientRect()
  const around = scroller ?? document.documentElement
  const room = Math.floor(around.getBoundingClientRect().left + around.clientLeft + around.clientWidth - own.right)
  if (room >= NARROWEST) return { at: 'margin', width: Math.min(room, COLUMN_WIDTH) }
  return { at: own.width >= INSIDE_WIDTH ? 'inside' : 'top', width: COLUMN_WIDTH }
}

function readIn(headings: readonly HTMLElement[], scroller: HTMLElement | null): number {
  if (scroller && scroller.scrollTop > 0 && scroller.scrollTop + scroller.clientHeight >= scroller.scrollHeight - 1) return headings.findLastIndex((heading) => !isFolded(heading))
  const top = (scroller?.getBoundingClientRect().top ?? 0) + READ_AT
  return Math.max(0, headings.findLastIndex((heading) => !isFolded(heading) && heading.getBoundingClientRect().top <= top))
}

export function useReading(ref: RefObject<HTMLDivElement | null>, text: string) {
  const [headings, setHeadings] = useState<readonly Heading[]>([])
  const [place, setPlace] = useState<Place>({ at: 'top', width: COLUMN_WIDTH })
  const [at, setAt] = useState(0)
  const settle = (next: Place) => setPlace((now) => (now.at === next.at && now.width === next.width ? now : next))
  const look = useEffectEvent((scroller: HTMLElement | null) => {
    if (!ref.current) return
    settle(placeOf(ref.current, scroller))
    setAt(readIn(headingsIn(ref.current), scroller))
  })
  useLayoutEffect(() => {
    const box = ref.current
    if (!box) return
    const found = headingsIn(box)
    const top = Math.min(...found.map((heading) => Number(heading.tagName.slice(1))))
    setHeadings(found.length < FEWEST ? [] : found.map((heading) => ({ text: heading.textContent.trim(), level: Math.min(2, Number(heading.tagName.slice(1)) - top) })))
    const scroller = scrollerOf(box)
    settle(placeOf(box, scroller))
    let cancel = () => {}
    const again = () => {
      cancel()
      cancel = frame(() => look(scroller))
    }
    const sizes = new ResizeObserver(again)
    sizes.observe(box)
    if (scroller) sizes.observe(scroller)
    scroller?.addEventListener('scroll', again, { passive: true })
    return () => {
      cancel()
      sizes.disconnect()
      scroller?.removeEventListener('scroll', again)
    }
  }, [ref, text])
  const go = (index: number) => {
    const heading = headingsIn(ref.current)[index]
    if (!heading) return
    showInFolds(heading)
    heading.scrollIntoView({ block: 'start' })
  }
  return { headings, place, at, go }
}
