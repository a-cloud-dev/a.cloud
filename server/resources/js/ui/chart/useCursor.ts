import { useState, type KeyboardEvent } from 'react'

export function useCursor(count: number) {
  const [held, setHeld] = useState<number | null>(null)
  const cursor = held === null || count === 0 ? null : Math.min(held, count - 1)
  const key = (event: KeyboardEvent) => {
    const step = { ArrowLeft: -1, ArrowRight: 1, Home: -count, End: count }[event.key]
    if (event.key === 'Escape') setHeld(null)
    else if (step !== undefined) setHeld(Math.max(0, Math.min(count - 1, cursor === null ? (step > 0 ? 0 : count - 1) + (Math.abs(step) === 1 ? 0 : step) : cursor + step)))
    else return
    event.preventDefault()
  }
  return { cursor, point: setHeld, key }
}
