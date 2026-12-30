import type { ReactNode } from 'react'
import { cn } from '../shadcn/utils'

type Props = { label: string; pressed: boolean; disabled?: boolean; onChange: (pressed: boolean) => void; face?: ReactNode }

export function ToggleChip({ label, pressed, disabled, onChange, face }: Props) {
  return (
    <button
      type="button"
      data-slot="toggle-chip"
      aria-pressed={pressed}
      disabled={disabled}
      aria-label={face ? label : undefined}
      title={face ? label : undefined}
      onClick={() => onChange(!pressed)}
      className={cn('relative inline-flex h-control shrink-0 cursor-pointer pointer-coarse:after:absolute pointer-coarse:after:inset-x-0 pointer-coarse:after:-inset-y-1.75 items-center rounded-md border px-2.5 text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring/40 disabled:cursor-default', pressed ? 'border-primary/40 bg-selected text-selected-foreground' : 'border-border bg-background text-foreground hover:bg-sidebar')}
    >
      {face ? <span aria-hidden className="pointer-events-none inline-flex">{face}</span> : label}
    </button>
  )
}
