import { useEffect, useRef, useState, type ReactElement, type ReactNode } from 'react'
import { flushSync } from 'react-dom'
import { Tooltip as Root, TooltipContent, TooltipTrigger } from '../shadcn/tooltip'

type Props = { label: ReactNode; shortcut?: string; children: ReactElement; placement?: 'top' | 'bottom' | 'left' | 'right'; align?: 'start' | 'center' | 'end'; distance?: number }

export function Tooltip({ label, shortcut, children, placement = 'bottom', align = 'center', distance }: Props) {
  const [open, setOpen] = useState(false)
  const trigger = useRef<HTMLButtonElement>(null)
  const change = (next: boolean) => {
    const element = trigger.current
    const wanted = element !== null && (element.matches(':hover') || element.matches(':focus-visible'))
    setOpen(next && wanted)
  }
  useEffect(() => {
    if (!open) return
    const leave = (event: KeyboardEvent) => (event.key === 'Escape' ? flushSync(() => setOpen(false)) : undefined)
    window.addEventListener('keydown', leave, { capture: true })
    return () => window.removeEventListener('keydown', leave, { capture: true })
  }, [open])
  return (
    <Root open={open} onOpenChange={change}>
      <TooltipTrigger ref={trigger} asChild>
        {children}
      </TooltipTrigger>
      <TooltipContent side={placement} align={align} sideOffset={distance}>
        {label}
        {shortcut ? <kbd className="font-sans text-xs opacity-70">{shortcut}</kbd> : null}
      </TooltipContent>
    </Root>
  )
}
