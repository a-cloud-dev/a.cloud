import { Trash2Icon } from 'lucide-react'
import type { KeyboardEvent } from 'react'
import { IconButton } from '../Button'
import type { Picked } from './useUnlink'

export function UnlinkButton({ picked, column, label, onRemove, onKey, onLeave }: { picked: Picked; column: number; label: string; onRemove: () => void; onKey: (event: KeyboardEvent) => void; onLeave: () => void }) {
  return (
    <span data-unlink className="absolute z-10 -translate-x-1/2 -translate-y-1/2 rounded-full border border-border bg-background shadow-md" style={{ left: column + picked.x, top: picked.y }}>
      <IconButton small tip={false} icon={Trash2Icon} label={label} data-focus="unlink" onClick={onRemove} onKeyDown={onKey} onBlur={onLeave} />
    </span>
  )
}
