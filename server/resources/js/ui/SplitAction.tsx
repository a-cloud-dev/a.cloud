import { EllipsisIcon } from 'lucide-react'
import { Button } from './Button'
import type { LucideIcon } from './Icon'
import { Menu, type MenuEntry } from './Menu'
import { Button as Base } from './shadcn/button'

type Props = { icon?: LucideIcon; label: string; disabled?: boolean; onClick: () => void; menuLabel: string; entries: readonly MenuEntry[] }

export function SplitAction({ icon, label, disabled, onClick, menuLabel, entries }: Props) {
  return (
    <div data-slot="split-action" className="flex gap-1">
      <Button variant="filled" icon={icon} align="start" block disabled={disabled} className="min-w-0 flex-1" onClick={onClick}>
        <span className="truncate">{label}</span>
      </Button>
      {entries.length === 0 ? null : <Menu align="end" entries={entries} trigger={<Base type="button" variant="outline" size="icon" aria-label={menuLabel}><EllipsisIcon /></Base>} />}
    </div>
  )
}
