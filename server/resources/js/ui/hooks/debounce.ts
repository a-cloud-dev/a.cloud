import { useEffect, useState } from 'react'
import { later } from '../timers'

type Debounced<Args extends unknown[]> = { call: (...args: Args) => void; cancel: () => void }

export function debounced<Args extends unknown[]>(run: (...args: Args) => void, ms: number): Debounced<Args> {
  let stop: (() => void) | null = null
  const cancel = () => {
    stop?.()
    stop = null
  }
  return {
    call: (...args) => {
      cancel()
      stop = later(() => {
        stop = null
        run(...args)
      }, ms)
    },
    cancel,
  }
}

export function useDebounced<T>(value: T, ms: number): T {
  const [settled, setSettled] = useState(value)
  useEffect(() => later(() => setSettled(value), ms), [value, ms])
  return settled
}

export function useDebouncedCallback<Args extends unknown[]>(run: (...args: Args) => void, ms: number): (...args: Args) => void {
  const [timer] = useState(() => debounced((pending: () => void) => pending(), ms))
  useEffect(() => timer.cancel, [timer])
  return (...args) => timer.call(() => run(...args))
}
