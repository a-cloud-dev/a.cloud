import type { FocusEventHandler, KeyboardEventHandler, ReactNode, Ref } from 'react'
import { usePaneResize } from './usePaneResize'
import { cn } from './shadcn/utils'

type ElementTag = 'aside' | 'nav' | 'section'

type ResizablePaneProps = {
  as?: ElementTag
  storageKey: string
  side: 'left' | 'right'
  defaultWidth: number
  minWidth: number
  maxWidth: number
  disabled?: boolean
  className?: string
  'aria-label'?: string
  tabIndex?: number
  'data-testid'?: string
  'data-tw'?: boolean
  'data-nav'?: string
  'data-beside'?: boolean
  ref?: Ref<HTMLElement>
  onKeyDown?: KeyboardEventHandler<HTMLElement>
  onFocusCapture?: FocusEventHandler<HTMLElement>
  children: ReactNode
}

export function ResizablePane({
  as = 'aside',
  storageKey,
  side,
  defaultWidth,
  minWidth,
  maxWidth,
  disabled = false,
  className,
  'aria-label': ariaLabel,
  tabIndex,
  'data-testid': testId,
  'data-tw': dataTw,
  'data-nav': dataNav,
  'data-beside': dataBeside,
  ref,
  onKeyDown,
  onFocusCapture,
  children,
}: ResizablePaneProps) {
  const { width, dragging, handleProps } = usePaneResize({ storageKey, side, defaultWidth, minWidth, maxWidth, disabled })
  const Tag = as
  return (
    <Tag
      ref={ref}
      aria-label={ariaLabel}
      tabIndex={tabIndex}
      data-testid={testId}
      data-tw={dataTw ? '' : undefined}
      data-nav={dataNav}
      data-beside={dataBeside ? '' : undefined}
      className={cn('relative flex shrink-0 flex-col', className)}
      style={disabled ? undefined : { width }}
      onKeyDown={onKeyDown}
      onFocusCapture={onFocusCapture}
    >
      {children}
      {disabled ? null : (
        <div
          role="separator"
          aria-label={ariaLabel}
          aria-orientation="vertical"
          aria-valuenow={width}
          aria-valuemin={minWidth}
          aria-valuemax={maxWidth}
          aria-valuetext={`${width}px`}
          tabIndex={0}
          data-testid={`resize-${storageKey}`}
          {...handleProps}
          className={cn(
            'group/resize absolute inset-y-0 z-20 w-2 cursor-col-resize touch-none select-none outline-none',
            side === 'left' ? '-right-1' : '-left-1',
          )}
        >
          <span
            aria-hidden
            className={cn(
              'pointer-events-none mx-auto block h-full w-px transition-colors duration-150',
              dragging ? 'bg-primary/60' : 'bg-transparent group-hover/resize:bg-primary/40 group-focus-visible/resize:bg-primary/50',
            )}
          />
        </div>
      )}
    </Tag>
  )
}
