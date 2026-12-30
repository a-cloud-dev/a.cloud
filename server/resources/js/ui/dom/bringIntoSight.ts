import { frame } from '../timers'
import { scrollerOf } from './showPlace'

const DRAWN_WITHIN_MS = 1000

export const placeOf = (owner: string, id: number): string => `${owner}:${id}`

function isInSight(element: HTMLElement): boolean {
  const { top, bottom } = element.getBoundingClientRect()
  const room = scrollerOf(element)?.getBoundingClientRect()
  return top >= Math.max(0, room?.top ?? 0) && bottom <= Math.min(innerHeight, room?.bottom ?? innerHeight)
}

export function showInMiddle(element: HTMLElement): void {
  if (isInSight(element)) return
  const room = scrollerOf(element)?.clientHeight ?? innerHeight
  element.scrollIntoView({ block: element.offsetHeight < room ? 'center' : 'start', inline: 'nearest' })
}

export function bringIntoSight(place: string): void {
  const until = performance.now() + DRAWN_WITHIN_MS
  const look = () => {
    const element = document.querySelector<HTMLElement>(`[data-place="${CSS.escape(place)}"]`)
    if (element) showInMiddle(element)
    else if (performance.now() < until) frame(look)
  }
  frame(() => frame(look))
}
