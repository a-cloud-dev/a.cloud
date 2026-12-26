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
