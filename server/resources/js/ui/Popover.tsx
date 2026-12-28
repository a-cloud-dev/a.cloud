import { useRef, type ReactElement, type ReactNode } from 'react'
import { Popover as Root, PopoverAnchor, PopoverContent, PopoverTrigger } from './shadcn/popover'
import { handOverOpener, openerBehind, openerOf, rememberOpener } from './dom/returnFocus'
import { keepOpenOnToast } from './shadcn/toasts'
import { cn } from './shadcn/utils'

export type Rect = { left: number; top: number; width: number; height: number }

type PopoverTarget = HTMLElement | Rect | { x: number; y: number } | null

type Props = {
  trigger?: ReactElement
  anchor?: ReactElement
  target?: PopoverTarget
  label?: string
  children: ReactNode
  open?: boolean
  onOpenChange?: (open: boolean) => void
  side?: 'top' | 'right' | 'bottom' | 'left'
  align?: 'start' | 'center' | 'end'
  size?: 'fit' | 'match' | 'narrow' | 'menu' | 'panel' | 'wide'
  padding?: 'none' | 'list' | 'normal' | 'roomy'
  focus?: 'move' | 'keep' | 'panel'
  restoreFocus?: boolean
  role?: 'dialog' | 'listbox' | 'toolbar'
  id?: string
  multiselectable?: boolean
  testId?: string
  width?: number
  within?: HTMLElement | null
}

const SIZES = { fit: 'w-auto', match: 'w-auto min-w-(--radix-popover-trigger-width)', narrow: 'w-64', menu: 'w-80', panel: 'w-96', wide: 'w-104' }

const PADDINGS = { none: 'p-0', list: 'scroll-thin max-h-80 overflow-y-auto p-1', normal: 'p-2', roomy: 'scroll-thin max-h-(--radix-popover-content-available-height) overflow-y-auto p-3' }

function rectOf(target: Exclude<PopoverTarget, null>): DOMRect {
  if (target instanceof HTMLElement) return target.getBoundingClientRect()
  if ('x' in target) return new DOMRect(target.x, target.y, 0, 0)
  return new DOMRect(target.left, target.top, target.width, target.height)
}

const prevent = (event: Event) => event.preventDefault()

function focusPanel(event: Event): void {
  event.preventDefault()
  if (event.currentTarget instanceof HTMLElement) event.currentTarget.focus()
}

export function Popover({ trigger, anchor, target, label, children, open, onOpenChange, side, align = 'start', size = 'fit', padding = 'normal', focus = 'move', restoreFocus = true, role = 'dialog', id, multiselectable, testId, width, within }: Props) {
  const keep = focus === 'keep'
  const opener = useRef<HTMLButtonElement>(null)
  const shown = target === undefined ? open : target !== null && open !== false
  const begin = (event: Event) => {
    if (event.currentTarget instanceof HTMLElement) rememberOpener(event.currentTarget, openerOf(document.activeElement))
    if (keep) event.preventDefault()
    else if (focus === 'panel') focusPanel(event)
  }
  const finish = (event: Event) => {
    if (keep || !restoreFocus || target) event.preventDefault()
    if (keep || !restoreFocus) return
    if (target instanceof HTMLElement) return target.focus()
    if (!(event.currentTarget instanceof HTMLElement)) return
    if (document.activeElement === document.body) (opener.current ?? openerBehind(event.currentTarget))?.focus()
    else handOverOpener(event.currentTarget)
  }
  return (
    <Root open={shown} onOpenChange={onOpenChange}>
      {trigger ? <PopoverTrigger asChild ref={opener}>{trigger}</PopoverTrigger> : null}
      {anchor ? <PopoverAnchor asChild>{anchor}</PopoverAnchor> : null}
      {target ? <PopoverAnchor virtualRef={{ current: { getBoundingClientRect: () => rectOf(target) } }} /> : null}
      <PopoverContent
        id={id}
        side={side}
        align={align}
        role={role}
        aria-label={label}
        aria-multiselectable={multiselectable}
        data-testid={testId}
        collisionPadding={8}
        collisionBoundary={within ?? undefined}
        onOpenAutoFocus={begin}
        onCloseAutoFocus={finish}
        onInteractOutside={keep ? prevent : keepOpenOnToast}
        onEscapeKeyDown={keep && !onOpenChange ? prevent : undefined}
        style={width === undefined ? undefined : { width }}
        className={cn('max-w-[calc(100vw-1rem)]', SIZES[size], PADDINGS[padding])}
      >
        {children}
      </PopoverContent>
    </Root>
  )
}
