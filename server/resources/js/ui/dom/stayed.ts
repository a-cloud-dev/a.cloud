import { createSignal } from '../../store'
import { later } from '../timers'

const LEAVES_WITHIN_MS = 500

const { tell, subscribe } = createSignal()
let forget = () => {}

export const whenStayed = subscribe
export const tellStayed = tell

export function awaitStay(): void {
  forget()
  let stop = later(() => {
    stop = later(() => {
      forget()
      tell()
    }, LEAVES_WITHIN_MS)
  }, 0)
  const ended = () => forget()
  window.addEventListener('pagehide', ended)
  forget = () => {
    stop()
    window.removeEventListener('pagehide', ended)
    forget = () => {}
  }
}
