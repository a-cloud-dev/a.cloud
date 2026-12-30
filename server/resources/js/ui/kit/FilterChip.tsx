import { Icon, type LucideIcon } from '../Icon'
import { Menu, type MenuEntry } from '../Menu'
import { cn } from '../shadcn/utils'
import { ChevronDownIcon, XIcon } from 'lucide-react'

type Props = { label: string; icon?: LucideIcon; value: string | null; entries: MenuEntry[]; onClear: () => void }

export function FilterChip({ label, value, entries, onClear }: Props) {
  const active = value !== null
  return (
    <span data-slot="filter-chip" className={cn('inline-flex h-control shrink-0 items-center rounded-md border text-sm pointer-coarse:h-11', active ? 'border-primary/40 bg-selected text-selected-foreground' : 'border-border bg-background text-foreground')}>
      <Menu
        trigger={
          <button type="button" aria-label={active ? `${label}: ${value}` : label} className="inline-flex cursor-pointer self-stretch items-center gap-1.5 rounded-md px-2.5 outline-none hover:bg-accent/60 focus-visible:ring-2 focus-visible:ring-ring/40">
            <span className="max-w-48 truncate">{value ?? label}</span>
            {active ? null : <Icon icon={ChevronDownIcon} size={14} className="text-subtle" />}
          </button>
        }
        entries={entries}
      />
      {active ? (
        <button type="button" aria-label={label} onClick={onClear} className="mr-0.5 inline-flex size-6 cursor-pointer items-center justify-center rounded-sm outline-none hover:bg-accent/60 focus-visible:ring-2 focus-visible:ring-ring/40">
          <XIcon className="size-3.5" />
        </button>
      ) : null}
    </span>
  )
}
