import type { KeyboardEventHandler, ReactElement, ReactNode, RefObject } from 'react'
import { Popover as Root, PopoverAnchor, PopoverContent, PopoverTrigger } from './shadcn/popover'
import { cn } from './shadcn/utils'

type Props = {
  trigger?: ReactElement
  anchor?: ReactElement
  anchorRef?: RefObject<HTMLElement | null>
  returnFocus?: () => void
  onKeyDown?: KeyboardEventHandler<HTMLDivElement>
  label?: string
  children: ReactNode
  open?: boolean
  onOpenChange?: (open: boolean) => void
  side?: 'top' | 'right' | 'bottom' | 'left'
  align?: 'start' | 'center' | 'end'
  size?: 'fit' | 'menu' | 'panel'
  flush?: boolean
  autoFocus?: boolean
  className?: string
  testId?: string
}

const SIZES = { fit: 'w-auto', menu: 'w-80', panel: 'w-96' }

export function Popover({ trigger, anchor, anchorRef, returnFocus, onKeyDown, label, children, open, onOpenChange, side, align = 'start', size = 'fit', flush = false, autoFocus = true, className, testId }: Props) {
  return (
    <Root open={open} onOpenChange={onOpenChange}>
      {trigger ? <PopoverTrigger asChild>{trigger}</PopoverTrigger> : null}
      {anchor ? <PopoverAnchor asChild>{anchor}</PopoverAnchor> : anchorRef ? <PopoverAnchor virtualRef={anchorRef} /> : null}
      <PopoverContent
        side={side}
        onKeyDown={onKeyDown}
        onCloseAutoFocus={returnFocus ? (event) => { event.preventDefault(); returnFocus() } : undefined}
        align={align}
        aria-label={label}
        data-testid={testId}
        onOpenAutoFocus={autoFocus ? undefined : (event) => event.preventDefault()}
        className={cn(SIZES[size], 'max-w-[calc(100vw-1rem)]', flush ? 'p-0' : 'p-2', className)}
      >
        {children}
      </PopoverContent>
    </Root>
  )
}
