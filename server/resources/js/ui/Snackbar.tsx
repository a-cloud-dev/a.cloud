import type { FocusEvent } from 'react'
import { Toaster } from './shadcn/sonner'

const cameByKeyboard = (element: Element): boolean => element.matches(':focus-visible')

function onlyKeyboardFindsItsWayBack(event: FocusEvent): void {
  if (!cameByKeyboard(event.target)) event.stopPropagation()
}

export function SnackbarHost() {
  return (
    <div className="contents" onFocusCapture={onlyKeyboardFindsItsWayBack}>
      <Toaster position="bottom-left" mobileOffset={{ bottom: 88 }} />
    </div>
  )
}
