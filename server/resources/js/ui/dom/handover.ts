import { later } from '../timers'

const ASK = 'acloud:handover'
const TAB = 'acloud-handover-'
const ARRIVES_MS = 8000
const CLOSES_MS = 400

export function giveToTab(address: string, prepared: Promise<unknown>): boolean {
  const tab = window.open(address, `${TAB}${crypto.randomUUID()}`)
  if (!tab) return false
  let stop = () => {}
  const answer = ({ source, origin, data }: MessageEvent<unknown>) => {
    if (source !== tab || origin !== location.origin || data !== ASK) return
    stop()
    void prepared.then((given) => void tab.postMessage(given, location.origin))
  }
  const cancel = later(() => stop(), ARRIVES_MS)
  stop = () => {
    cancel()
    window.removeEventListener('message', answer)
  }
  window.addEventListener('message', answer)
  return true
}

export function takeFromOpener<T>(): Promise<T | null> | null {
  const opener: Window | null = window.opener
  if (!opener || !window.name.startsWith(TAB)) return null
  window.name = ''
  return new Promise((resolve) => {
    let cancel = () => {}
    const end = (given: T | null) => {
      cancel()
      window.removeEventListener('message', hear)
      window.opener = null
      resolve(given)
    }
    const hear = ({ source, origin, data }: MessageEvent<T | null>) => {
      if (source === opener && origin === location.origin) end(data)
    }
    cancel = later(() => end(null), ARRIVES_MS)
    window.addEventListener('message', hear)
    opener.postMessage(ASK, location.origin)
  })
}

export function closeTab(otherwise: () => void): void {
  window.close()
  later(() => {
    if (!window.closed && document.visibilityState === 'visible') otherwise()
  }, CLOSES_MS)
}
