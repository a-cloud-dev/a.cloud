import { Avatar } from '../Avatar'
import { Frame } from '../Box'
import { RowButton } from '../kit'
import { cn } from '../cn'
import type { TriggerItem } from './types'

type Props = { id: string; label: string; emptyText: string; items: readonly TriggerItem[]; active: number; onPick: (item: TriggerItem) => void }

export function TriggerList({ id, label, emptyText, items, active, onPick }: Props) {
  return (
    <Frame tone="elevated" className="absolute right-0 bottom-full left-0 z-10 mb-1 max-h-60 overflow-y-auto p-1">
      {items.length === 0 ? <p role="status" className="px-2 py-1.5 text-sm text-muted-foreground">{emptyText}</p> : null}
      <ul id={id} role="listbox" aria-label={label}>
        {items.map((item, index) => (
          <li key={item.id} id={`${id}-${index}`} role="option" aria-selected={index === active}>
            <RowButton
              tabIndex={-1}
              onMouseDown={(event) => {
                event.preventDefault()
                onPick(item)
              }}
              className={cn('gap-2 px-2 text-base', index === active && 'bg-accent')}
            >
              {item.avatar ? <Avatar name={item.avatar} size={20} /> : null}
              <span className="min-w-0 flex-1 truncate">{item.label}</span>
              {item.detail ? <span className="shrink-0 text-xs text-subtle">{item.detail}</span> : null}
            </RowButton>
          </li>
        ))}
      </ul>
    </Frame>
  )
}
