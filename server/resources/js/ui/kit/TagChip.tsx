import { XIcon } from 'lucide-react'
import { cn } from '../shadcn/utils'
import { CHIP } from './chip'

type Props = { label: string; selected?: boolean; onClick?: () => void; onDelete?: () => void; deleteLabel?: string; hint?: string }

export function TagChip({ label, selected, onClick, onDelete, deleteLabel, hint }: Props) {
  const tone = selected ? 'bg-selected text-selected-foreground' : 'bg-muted text-foreground'
  return (
    <span data-slot="tag-chip" className={cn(CHIP, 'h-5.5 gap-0.5', tone)}>
      {onClick ? (
        <button type="button" title={hint} aria-pressed={selected} onClick={onClick} className="h-full cursor-pointer rounded-sm px-1.5 outline-none hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring/40">
          {label}
        </button>
      ) : (
        <span className="px-1.5">{label}</span>
      )}
      {onDelete ? (
        <button type="button" aria-label={deleteLabel ?? label} onClick={onDelete} className="-ml-1 inline-flex size-5 cursor-pointer items-center justify-center rounded-sm text-muted-foreground outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring/40">
          <XIcon className="size-3" />
        </button>
      ) : null}
    </span>
  )
}
