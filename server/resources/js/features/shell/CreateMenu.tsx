import { ChevronDownIcon, PlusIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { Button, IconButton } from '@/ui/Button'
import { useAppBar, type AppPrimary } from '@/ui/hooks/appBar'
import { useContributedNewEntries } from '@/ui/hooks/newEntries'
import { Menu, type MenuEntry } from '@/ui/Menu'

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
      <div className="[&>[data-slot=menu-trigger]]:w-full">
        <Menu
          entries={entries}
          trigger={
            <Button variant="filled" icon={PlusIcon} endIcon={ChevronDownIcon} block>
              {t('shell.new')}
            </Button>
          }
        />
      </div>
    )
  }
  return (
    <div className="flex gap-px">
      <Button variant="filled" icon={primary.icon} disabled={primary.disabled} className={entries.length > 0 ? 'min-w-0 flex-1 rounded-r-none' : 'min-w-0 flex-1'} onClick={primary.run}>
        <span className="truncate">{primary.label}</span>
      </Button>
      {entries.length > 0 ? <Menu align="end" entries={entries} trigger={<IconButton filled icon={ChevronDownIcon} label={t('shell.new.more')} className="rounded-l-none" />} /> : null}
    </div>
  )
}
