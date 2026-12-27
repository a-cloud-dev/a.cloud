import { useT } from '@/i18n'
import { EllipsisIcon } from 'lucide-react'
import { Button } from './Button'
import type { LucideIcon } from './Icon'
import { Menu, type MenuEntry } from './Menu'
import { Button as Base } from './shadcn/button'

type Props = { icon?: LucideIcon; label: string; disabled?: boolean; onClick?: () => void; entries: readonly MenuEntry[] }

export function SplitAction({ icon, label, disabled, onClick, entries }: Props) {
  const t = useT()
  return (
    <div data-slot="split-action" className="flex gap-1">
      <Button variant="filled" icon={icon} align="start" block disabled={disabled} className="min-w-0 flex-1" onClick={onClick}>
        <span className="truncate">{label}</span>
      </Button>
      {entries.length === 0 ? null : <Menu align="end" entries={entries} trigger={<Base type="button" variant="outline" size="icon" aria-label={t('shell.new.more')}><EllipsisIcon /></Base>} />}
    </div>
  )
}
