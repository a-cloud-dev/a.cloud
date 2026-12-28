import { useEffect, useState, type FocusEvent } from 'react'
import { ToastKeys } from './ToastKeys'
import { later } from './timers'
import type { Toaster } from './shadcn/sonner'

const AGAIN_AFTER_MS = 5000

const cameByKeyboard = (element: Element): boolean => element.matches(':focus-visible')

function onlyKeyboardFindsItsWayBack(event: FocusEvent): void {
  if (!cameByKeyboard(event.target)) event.stopPropagation()
}

function useToaster(): { Toaster: typeof Toaster } | null {
  const [found, setFound] = useState<{ Toaster: typeof Toaster } | null>(null)
  const [tries, setTries] = useState(0)
  useEffect(() => {
    let cancel = () => {}
    let isGone = false
    import('./shadcn/sonner').then(
      (module) => (isGone ? undefined : setFound(module)),
      () => (isGone ? undefined : (cancel = later(() => setTries((count) => count + 1), AGAIN_AFTER_MS))),
    )
    return () => {
      isGone = true
      cancel()
    }
  }, [tries])
  return found
}

export function SnackbarHost() {
  const late = useToaster()
  return (
    <ToastKeys onFocusCapture={onlyKeyboardFindsItsWayBack}>
      {late ? <late.Toaster position="bottom-left" mobileOffset={{ bottom: 'var(--toast-room)' }} /> : null}
    </ToastKeys>
  )
}
