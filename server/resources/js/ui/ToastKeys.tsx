import { useEffect, useEffectEvent, useRef, useState, type FocusEvent, type ReactNode } from 'react'
import { FocusScope } from 'radix-ui/internal'
import { giveFocus } from './dom/returnFocus'
import { later } from './timers'

const TOAST_BUTTON = '[data-sonner-toast] button'

const isReach = (event: KeyboardEvent) => event.altKey && event.code === 'KeyT'

export function ToastKeys({ children, ...rest }: { children: ReactNode; onFocusCapture: (event: FocusEvent) => void }) {
  const host = useRef<HTMLDivElement>(null)
  const from = useRef<HTMLElement | null>(null)
  const [reached, setReached] = useState(false)
  const leave = () => {
    setReached(false)
    const back = from.current
    from.current = null
    later(() => back?.isConnected && giveFocus(back), 0)
  }
  const leaveWithToast = useEffectEvent(() => {
    if (!host.current?.querySelector(TOAST_BUTTON)) leave()
  })
  const press = useEffectEvent((event: KeyboardEvent) => {
    const button = host.current?.querySelector<HTMLElement>(TOAST_BUTTON)
    if (isReach(event) && button) {
      event.preventDefault()
      event.stopImmediatePropagation()
      if (!reached && document.activeElement instanceof HTMLElement) from.current = document.activeElement
      setReached(true)
      later(() => button.focus(), 0)
    } else if (reached && event.key === 'Escape') {
      event.preventDefault()
      event.stopImmediatePropagation()
      leave()
    }
  })
  useEffect(() => {
    window.addEventListener('keydown', press, { capture: true })
    return () => window.removeEventListener('keydown', press, { capture: true })
  }, [])
  useEffect(() => {
    if (!reached || !host.current) return
    const toasts = new MutationObserver(leaveWithToast)
    toasts.observe(host.current, { childList: true, subtree: true })
    return () => toasts.disconnect()
  }, [reached])
  const forget = ({ relatedTarget }: FocusEvent) => {
    if (relatedTarget instanceof Node && !host.current?.contains(relatedTarget)) setReached(false)
  }
  return (
    <div ref={host} className="contents" onClick={reached ? leave : undefined} onBlur={forget} {...rest}>
      {reached ? <FocusScope.Root onMountAutoFocus={(event) => event.preventDefault()} onUnmountAutoFocus={(event) => event.preventDefault()} /> : null}
      {children}
    </div>
  )
}
