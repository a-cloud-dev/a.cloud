import { useEffectEvent, useLayoutEffect, useState, type RefObject } from 'react'
import { frame } from '../timers'
import { scrollerOf } from '../dom/showPlace'

type Heading = { text: string; level: number }
type Place = 'margin' | 'inside' | 'top'

const FEWEST = 3
const COLUMN_WIDTH = 256
const INSIDE_WIDTH = 1024
const READ_AT = 96
const HEADINGS = ':is(h1, h2, h3, h4, h5, h6)'

const headingsIn = (box: HTMLElement | null): HTMLElement[] => [...(box?.querySelectorAll<HTMLElement>(`.ProseMirror > ${HEADINGS}`) ?? [])].filter((heading) => heading.textContent.trim() !== '')

function placeOf(box: HTMLElement, scroller: HTMLElement | null): Place {
  const own = box.getBoundingClientRect()
  const room = (scroller ?? document.documentElement).getBoundingClientRect().right - own.right
  if (room >= COLUMN_WIDTH) return 'margin'
  return own.width >= INSIDE_WIDTH ? 'inside' : 'top'
}

function readIn(headings: readonly HTMLElement[], scroller: HTMLElement | null): number {
  if (scroller && scroller.scrollTop > 0 && scroller.scrollTop + scroller.clientHeight >= scroller.scrollHeight - 1) return headings.length - 1
  const top = (scroller?.getBoundingClientRect().top ?? 0) + READ_AT
  return Math.max(0, headings.findLastIndex((heading) => heading.getBoundingClientRect().top <= top))
}

export function useReading(ref: RefObject<HTMLDivElement | null>, text: string) {
  const [headings, setHeadings] = useState<readonly Heading[]>([])
  const [place, setPlace] = useState<Place>('top')
  const [at, setAt] = useState(0)
  const look = useEffectEvent((scroller: HTMLElement | null) => {
    if (!ref.current) return
    setPlace(placeOf(ref.current, scroller))
    setAt(readIn(headingsIn(ref.current), scroller))
  })
  useLayoutEffect(() => {
    const box = ref.current
    if (!box) return
    const found = headingsIn(box)
    const top = Math.min(...found.map((heading) => Number(heading.tagName.slice(1))))
    setHeadings(found.length < FEWEST ? [] : found.map((heading) => ({ text: heading.textContent.trim(), level: Math.min(2, Number(heading.tagName.slice(1)) - top) })))
    const scroller = scrollerOf(box)
    setPlace(placeOf(box, scroller))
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
    heading?.scrollIntoView({ block: 'start' })
  }
  return { headings, place, at, go }
}
