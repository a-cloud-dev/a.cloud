import type { ReactNode } from 'react'
import { CheckIcon, MinusIcon } from 'lucide-react'
import { cn } from '../shadcn/utils'

type Props = { id?: string; selected: boolean; mixed?: boolean; active?: boolean; disabled?: boolean; checkable?: boolean; reached?: boolean; onPick: () => void; onHover?: () => void; children: ReactNode }

export function Option({ id, selected, mixed = false, active = false, disabled = false, checkable = false, reached = checkable, onPick, onHover, children }: Props) {
  return (
    <div
      id={id}
      data-slot="option"
      role="option"
      aria-selected={selected}
      aria-disabled={disabled || undefined}
      aria-checked={mixed ? 'mixed' : undefined}
      tabIndex={reached ? 0 : -1}
      onMouseDown={(event) => (reached ? undefined : event.preventDefault())}
      onMouseEnter={onHover}
      onClick={onPick}
      onKeyDown={(event) => {
        if (event.key !== 'Enter' && event.key !== ' ') return
        event.preventDefault()
        onPick()
      }}
      className={cn('flex min-h-control pointer-coarse:min-h-11 w-full cursor-pointer items-center gap-2 rounded-sm px-2 text-left text-sm outline-none hover:bg-accent focus-visible:bg-accent', active && 'bg-accent', disabled && 'cursor-not-allowed', selected && 'font-medium')}
    >
      {checkable ? <span className="flex size-4 shrink-0 items-center justify-center">{mixed ? <MinusIcon className="size-4" /> : selected ? <CheckIcon className="size-4" /> : null}</span> : null}
      {children}
    </div>
  )
}
