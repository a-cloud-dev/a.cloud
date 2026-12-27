import { useRef, type ReactNode } from 'react'
import { useIsPhone } from './hooks/useMediaQuery'
import { useFocusBack } from './useFocusBack'
import { useReturnFocus } from './hooks/useReturnFocus'
import { useRoomBeside } from './useRoomBeside'
import { ResizablePane } from './ResizablePane'
import { cn } from './shadcn/utils'
import { Sheet, SheetContent, SheetTitle } from './shadcn/sheet'

const CONTENT_MIN = 480

type PaneWidths = { default: number; min: number; max: number }

export function useSidePane(widths: PaneWidths, closable: boolean) {
  const ref = useRef<HTMLSpanElement>(null)
  const room = useRoomBeside(ref)
  const phone = useIsPhone()
  const tight = typeof room === 'number' && room - widths.min < CONTENT_MIN
  const most = typeof room === 'number' ? Math.max(widths.min, Math.min(widths.max, room - CONTENT_MIN)) : widths.max
  return { anchor: <span ref={ref} hidden />, known: phone || room !== undefined, covering: phone || (tight && closable), widths: { ...widths, max: most } }
}

type Props = { pane: ReturnType<typeof useSidePane>; storageKey: string; label: string; onClose: (() => void) | undefined; takesFocus?: boolean; className?: string; testId?: string; children: ReactNode }

function Beside({ pane, storageKey, label, onClose, takesFocus = false, className, testId, children }: Props) {
  const host = useRef<HTMLElement>(null)
  const remember = useFocusBack(host, takesFocus)
  return (
    <ResizablePane
      ref={host}
      storageKey={storageKey}
      side="right"
      defaultWidth={pane.widths.default}
      minWidth={pane.widths.min}
      maxWidth={pane.widths.max}
      aria-label={label}
      tabIndex={-1}
      data-testid={testId}
      className={cn('min-h-0 border-l border-border bg-background outline-none', className)}
      onFocusCapture={remember}
      onKeyDown={(event) => {
        if (event.key === 'Escape' && !event.defaultPrevented) onClose?.()
      }}
    >
      {children}
    </ResizablePane>
  )
}

export function SidePane(props: Props) {
  const { pane, label, onClose, className, testId, children } = props
  const focus = useReturnFocus()
  if (!pane.covering) return <Beside {...props} />
  return (
    <Sheet open onOpenChange={(open) => (open ? undefined : onClose?.())}>
      <SheetContent side="right" aria-describedby={undefined} data-testid={testId} className={cn('w-full max-w-full bg-background sm:w-md', className)} {...focus}>
        <SheetTitle className="sr-only">{label}</SheetTitle>
        {children}
      </SheetContent>
    </Sheet>
  )
}
