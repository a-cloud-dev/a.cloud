import { PlusIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { Button, IconButton } from '@/ui/Button'
import { useAppBar, type AppPrimary } from '@/ui/hooks/appBar'
import { useContributedNewEntries } from '@/ui/hooks/newEntries'
import { Menu, type MenuEntry } from '@/ui/Menu'
import { SplitAction } from '@/ui/SplitAction'

type Creating = { primary: AppPrimary | null; entries: MenuEntry[] }

function useCreating(): Creating {
  const { primary } = useAppBar()
  const contributed = useContributedNewEntries()
  return { primary, entries: contributed.filter((entry) => entry.kind !== 'separator') }
}

export function CreateMenu({ compact = false }: { compact?: boolean }) {
  const t = useT()
  const { primary, entries } = useCreating()
  const all: MenuEntry[] = primary ? [{ id: 'primary', label: primary.label, icon: primary.icon, disabled: primary.disabled, onSelect: primary.run }, ...entries] : entries
  if (all.length === 0) return null
  const trigger = compact ? (
    <IconButton icon={PlusIcon} label={t('shell.new')} />
  ) : (
    <Button variant="filled" icon={PlusIcon}>
      {t('shell.new')}
    </Button>
  )
  return <Menu align="end" entries={all} trigger={trigger} />
}

export function SideCreate() {
  const t = useT()
  const { primary, entries } = useCreating()
  if (!primary) {
    if (entries.length === 0) return null
    return (
      <Menu
        entries={entries}
        trigger={
          <Button variant="filled" icon={PlusIcon} align="start" block>
            {t('shell.new')}
          </Button>
        }
      />
    )
  }
  return <SplitAction icon={primary.icon} label={primary.label} disabled={primary.disabled} onClick={primary.run} menuLabel={t('shell.new.more')} entries={entries} />
}
