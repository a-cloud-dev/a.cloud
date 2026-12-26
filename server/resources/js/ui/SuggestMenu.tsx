import type { ReactElement } from 'react'
import { glyph, type LucideIcon } from './Icon'
import { Option } from './kit/Option'
import { Popover, type Rect } from './Popover'

export type Suggestion = { id: string; label: string; description?: string; icon?: LucideIcon | ReactElement; group?: string }

type Props = {
  open: boolean
  rect: Rect | null
  label: string
  items: readonly Suggestion[]
  active: number
  emptyText: string
  onPick: (index: number) => void
  onHover?: (index: number) => void
  onClose: () => void
}

export function SuggestMenu({ open, rect, label, items, active, emptyText, onPick, onHover, onClose }: Props) {
  return (
    <Popover focus="keep" open={open} onOpenChange={onClose} target={rect} role="listbox" size="menu" padding="list" label={label}>
      {items.length === 0 ? <p className="px-2 py-2 text-sm text-muted-foreground">{emptyText}</p> : null}
      {items.map((item, index) => (
        <div key={item.id}>
          {item.group && item.group !== items[index - 1]?.group ? <p className="px-2 pt-2 pb-0.5 text-xs text-subtle">{item.group}</p> : null}
          <Option selected={index === active} active={index === active} onHover={() => onHover?.(index)} onPick={() => onPick(index)}>
            {item.icon ? <span className="inline-flex shrink-0 text-muted-foreground">{glyph(item.icon, 16)}</span> : null}
            <span className="min-w-0 flex-1">
              <span className="block truncate">{item.label}</span>
              {item.description ? <span className="block truncate text-xs text-muted-foreground">{item.description}</span> : null}
            </span>
          </Option>
        </div>
      ))}
    </Popover>
  )
}
