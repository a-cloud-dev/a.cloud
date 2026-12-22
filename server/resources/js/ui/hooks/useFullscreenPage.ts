import { useSyncExternalStore } from 'react'

function subscribe(notify: () => void): () => void {
  document.addEventListener('fullscreenchange', notify)
  return () => document.removeEventListener('fullscreenchange', notify)
}

export function useFullscreenPage(): { on: boolean; available: boolean; canShare: boolean; toggle: () => void } {
  const on = useSyncExternalStore(subscribe, () => document.fullscreenElement !== null, () => false)
  const toggle = () => {
    const change = document.fullscreenElement ? document.exitFullscreen() : document.documentElement.requestFullscreen()
    void change.catch(() => undefined)
  }
  return { on, available: document.fullscreenEnabled === true, canShare: typeof navigator.mediaDevices?.getDisplayMedia === 'function', toggle }
}
