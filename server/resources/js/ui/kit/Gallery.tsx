import type { ReactNode } from 'react'
import { cn } from '../shadcn/utils'

export type GalleryItem = { id: string; preview: ReactNode; label: string }

type Props = { items: readonly GalleryItem[]; columns?: number; selected?: string | null; onPick: (id: string) => void; onHighlight?: (id: string | null) => void }

export function Gallery({ items, columns = 4, selected = null, onPick, onHighlight }: Props) {
  return (
    <div role="listbox" className="grid gap-1.5" style={{ gridTemplateColumns: `repeat(${columns}, 1fr)` }}>
      {items.map((item) => {
        const chosen = item.id === selected
        return (
          <button
            key={item.id}
            type="button"
            role="option"
            aria-selected={chosen}
            aria-label={item.label}
            onClick={() => onPick(item.id)}
            onMouseEnter={() => onHighlight?.(item.id)}
            onMouseLeave={() => onHighlight?.(null)}
            onFocus={() => onHighlight?.(item.id)}
            onBlur={() => onHighlight?.(null)}
            className={cn(
              'flex cursor-pointer flex-col items-center gap-1 rounded-md border bg-transparent p-1.5 text-foreground outline-none hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring/40',
              chosen ? 'border-primary bg-selected hover:bg-selected' : 'border-border',
            )}
          >
            <span className="grid min-h-10 w-full place-items-center overflow-hidden">{item.preview}</span>
            <span className="max-w-full truncate text-xs">{item.label}</span>
          </button>
        )
      })}
    </div>
  )
}
