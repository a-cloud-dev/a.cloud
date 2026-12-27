import { router } from '@inertiajs/react'
import { frame } from '../timers'

type Place = { top: number; left: number }

const placeOf = ({ scrollTop, scrollLeft }: Element): Place => ({ top: scrollTop, left: scrollLeft })

function holdScroll(): void {
  const places = new Map<Element, Place>([...document.querySelectorAll('[scroll-region]')].map((region) => [region, placeOf(region)]))
  const moved = ({ target }: Event) => {
    if (target instanceof Element && places.has(target)) places.set(target, placeOf(target))
  }
  document.addEventListener('scroll', moved, true)
  frame(() => {
    document.removeEventListener('scroll', moved, true)
    for (const [region, { top, left }] of places) {
      if (region.scrollTop !== top || region.scrollLeft !== left) region.scrollTo({ top, left, behavior: 'instant' })
    }
  })
}

export function keepScroll(): () => void {
  const stops = [router.on('success', holdScroll), router.on('error', holdScroll), router.on('clientVisit', holdScroll)]
  return () => stops.forEach((stop) => stop())
}
