import { useEffect, useState } from 'react'
import { later } from './timers'

const REST_MS = 150
const DOWN = 2

const isAtEnd = (box: Element) => box.scrollTop + box.clientHeight >= box.scrollHeight - 1

const heard = new Set<(away: boolean) => void>()

export const scrolledInFrame = (away: boolean): void => heard.forEach((hear) => hear(away))

export function useScrollAway(): { away: boolean; show: () => void } {
  const [away, setAway] = useState(false)
  useEffect(() => {
    const known = new WeakMap<Element, number>()
    let cancel = () => {}
    const read = ({ target }: Event) => {
      const box = target instanceof Element ? target : document.scrollingElement
      if (!box) return
      const before = known.get(box) ?? box.scrollTop
      known.set(box, box.scrollTop)
      cancel()
      if (box.scrollTop < before) setAway(false)
      else if (box.scrollTop > before + DOWN) setAway(true)
      if (isAtEnd(box)) cancel = later(() => setAway(false), REST_MS)
    }
    heard.add(setAway)
    document.addEventListener('scroll', read, { capture: true, passive: true })
    return () => {
      cancel()
      heard.delete(setAway)
      document.removeEventListener('scroll', read, { capture: true })
    }
  }, [])
  return { away, show: () => setAway(false) }
}
