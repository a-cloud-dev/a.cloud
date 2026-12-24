import { useSyncExternalStore } from 'react'

const COVERED_PX = 150
const TAKES_TEXT = 'textarea, [contenteditable="true"], [contenteditable=""], input:not([type="checkbox"], [type="radio"], [type="button"], [type="submit"], [type="range"], [type="color"], [type="file"])'

function watch(notify: () => void): () => void {
  document.addEventListener('focusin', notify)
  document.addEventListener('focusout', notify)
  window.visualViewport?.addEventListener('resize', notify)
  return () => {
    document.removeEventListener('focusin', notify)
    document.removeEventListener('focusout', notify)
    window.visualViewport?.removeEventListener('resize', notify)
  }
}

function isOpen(): boolean {
  const seen = window.visualViewport
  const covered = seen ? window.innerHeight - seen.height * seen.scale : 0
  return covered > COVERED_PX || document.activeElement?.matches(TAKES_TEXT) === true
}

export function useKeyboardOpen(): boolean {
  return useSyncExternalStore(watch, isOpen, () => false)
}
