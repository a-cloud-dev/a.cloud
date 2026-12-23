import { useRef, type TouchEvent } from 'react'
import { later } from '../timers'

const HOLD = 400
const SLIP = 8

type Spot = { key: string; offset: number; height: number }

type Carry = { key: string; x: number; y: number; held: boolean; stop: () => void }

type Handlers = { lift: (key: string) => void; over: (spot: Spot | null) => void; drop: () => void; cancel: () => void }

function spotAt(x: number, y: number): Spot | null {
  const row = document.elementFromPoint(x, y)?.closest<HTMLElement>('[data-tree-key]')
  if (!row?.dataset.treeKey) return null
  const box = row.getBoundingClientRect()
  return { key: row.dataset.treeKey, offset: y - box.top, height: box.height }
}

export function holdStill(element: HTMLElement | null): (() => void) | undefined {
  if (!element) return undefined
  const stop = (event: Event) => {
    if (element.dataset.carrying !== undefined) event.preventDefault()
  }
  element.addEventListener('touchmove', stop, { passive: false })
  return () => element.removeEventListener('touchmove', stop)
}

export function useTouchCarry({ lift, over, drop, cancel }: Handlers) {
  const carry = useRef<Carry | null>(null)
  const end = () => {
    const now = carry.current
    now?.stop()
    carry.current = null
    return now
  }
  return {
    isCarrying: () => carry.current !== null,
    touch: (key: string) => ({
      onTouchStart: (event: TouchEvent) => {
        end()
        const finger = event.touches[0]
        if (!finger || event.touches.length > 1) return
        const next: Carry = { key, x: finger.clientX, y: finger.clientY, held: false, stop: () => undefined }
        next.stop = later(() => {
          next.held = true
          lift(key)
        }, HOLD)
        carry.current = next
      },
      onTouchMove: (event: TouchEvent) => {
        const now = carry.current
        const finger = event.touches[0]
        if (!now || !finger) return
        if (now.held) over(spotAt(finger.clientX, finger.clientY))
        else if (Math.hypot(finger.clientX - now.x, finger.clientY - now.y) > SLIP) end()
      },
      onTouchEnd: (event: TouchEvent) => {
        if (!end()?.held) return
        event.preventDefault()
        drop()
      },
      onTouchCancel: () => {
        if (end()?.held) cancel()
      },
    }),
  }
}
