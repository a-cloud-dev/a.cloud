import { useEffect, useRef, useState, type KeyboardEvent } from 'react'
import { frame } from '../timers'
import { useMediaQuery } from './useMediaQuery'

export type Reach = { back: boolean; forward: boolean }

const PAGE = 0.8

export function reachOf(left: number, width: number, total: number): Reach {
  return { back: left > 1, forward: left + width < total - 1 }
}

export function useScrollReach<T extends HTMLElement = HTMLUListElement>(count: number) {
  const ref = useRef<T>(null)
  const [reach, setReach] = useState<Reach>({ back: false, forward: false })
  const isReduced = useMediaQuery('(prefers-reduced-motion: reduce)')
  useEffect(() => {
    const element = ref.current
    if (!element) return
    let cancel: (() => void) | null = null
    const read = () => {
      cancel = null
      const next = reachOf(element.scrollLeft, element.clientWidth, element.scrollWidth)
      setReach((known) => (known.back === next.back && known.forward === next.forward ? known : next))
    }
    const schedule = () => {
      cancel ??= frame(read)
    }
    const observer = new ResizeObserver(schedule)
    observer.observe(element)
    element.addEventListener('scroll', schedule, { passive: true })
    element.addEventListener('load', schedule, true)
    return () => {
      observer.disconnect()
      element.removeEventListener('scroll', schedule)
      element.removeEventListener('load', schedule, true)
      cancel?.()
    }
  }, [count])
  const scroll = (direction: -1 | 1) => {
    const element = ref.current
    element?.scrollBy({ left: direction * element.clientWidth * PAGE, behavior: isReduced ? 'auto' : 'smooth' })
  }
  return { ref, reach, scroll }
}

export function moveAmongButtons(event: KeyboardEvent<HTMLElement>): void {
  const step = event.key === 'ArrowLeft' ? -1 : event.key === 'ArrowRight' ? 1 : 0
  if (step === 0) return
  const buttons = [...event.currentTarget.querySelectorAll('button')]
  const target = buttons[buttons.findIndex((button) => button === event.target) + step]
  if (!target) return
  event.preventDefault()
  target.focus()
}

export const FADES_ON = 'mask-r-from-85%'
