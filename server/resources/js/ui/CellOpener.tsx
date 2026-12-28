import type { ComponentProps } from 'react'
import { focusCellInColumn } from './dom/focusCell'
import { cn } from './shadcn/utils'

export function CellOpener({ className, onKeyDown, ...props }: ComponentProps<'button'>) {
  return (
    <button
      type="button"
      data-cell-opener
      onKeyDown={(event) => {
        if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return onKeyDown?.(event)
        if (event.shiftKey && event.currentTarget.closest('[data-row-mark]')) return
        event.preventDefault()
        if (event.currentTarget.dataset.state !== 'open') focusCellInColumn(event.currentTarget, event.key === 'ArrowUp')
      }}
      className={cn('flex h-control w-full min-w-0 cursor-pointer items-center rounded-md px-2 text-left outline-none hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring/40 data-[state=open]:bg-accent', className)}
      {...props}
    />
  )
}
