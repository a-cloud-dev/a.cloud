import type { KeyboardEvent, ReactNode } from 'react'
import { MaximizeIcon, MinimizeIcon, MinusIcon, XIcon } from 'lucide-react'
import { IconButton } from './Button'
import { cn } from './cn'
import { matches } from './hooks/hotkeys'

export type DockWindowProps = {
  label: string
  title: string
  minimized?: boolean
  large?: boolean
  busy?: boolean
  onClose: () => void
  onMinimize: () => void
  onEnlarge: () => void
  onKeys?: Readonly<Record<string, () => void>>
  texts: { minimize: string; enlarge: string; close: string }
  footer?: ReactNode
  children: ReactNode
}

const FRAME = 'fixed inset-0 z-30 flex flex-col border border-border bg-popover shadow-lg md:inset-auto md:right-6 md:bottom-0 md:rounded-t-lg'

export function DockWindow({ label, title, minimized = false, large = false, busy = false, onClose, onMinimize, onEnlarge, onKeys = {}, texts, footer, children }: DockWindowProps) {
  const onKeyDown = (event: KeyboardEvent<HTMLElement>) => {
    const inside = event.target instanceof Node && event.currentTarget.contains(event.target)
    if (!inside || busy || event.defaultPrevented || event.nativeEvent.isComposing) return
    const keys = Object.keys(onKeys).find((wanted) => matches(wanted, event))
    const run = keys === undefined ? undefined : onKeys[keys]
    if (run) {
      event.preventDefault()
      run()
    } else if (event.key === 'Escape') onClose()
  }
  return (
    <div role="dialog" aria-label={label} data-slot="dock-window" onKeyDown={onKeyDown} className={cn(FRAME, large ? 'md:inset-10 md:w-auto md:rounded-lg' : 'md:h-140 md:w-panel', minimized && 'md:h-auto')}>
      <header className="flex h-control shrink-0 items-center gap-1 border-b border-border bg-muted px-3 md:rounded-t-lg">
        <h2 className="min-w-0 flex-1 truncate text-base font-semibold">{title}</h2>
        <IconButton small icon={MinusIcon} label={texts.minimize} onClick={onMinimize} />
        <IconButton small icon={large ? MinimizeIcon : MaximizeIcon} label={texts.enlarge} onClick={onEnlarge} />
        <IconButton small icon={XIcon} label={texts.close} disabled={busy} onClick={onClose} />
      </header>
      {minimized ? null : (
        <>
          <div className="scroll-thin flex min-h-0 flex-1 flex-col overflow-y-auto">{children}</div>
          {footer ? <footer className="flex h-toolbar shrink-0 items-center gap-1 border-t border-border px-3">{footer}</footer> : null}
        </>
      )}
    </div>
  )
}
