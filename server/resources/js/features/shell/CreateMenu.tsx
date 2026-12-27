import { ChevronDownIcon, PlusIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { Button, IconButton } from '@/ui/Button'
import { useAppBar, type AppPrimary } from '@/ui/appBar'
import { useContributedNewEntries } from '@/ui/newEntries'
import { Menu, type MenuEntry } from '@/ui/Menu'
import { RoundAction } from '@/ui/RoundAction'
import { SplitAction } from '@/ui/SplitAction'

type Creating = { primary: AppPrimary | null; entries: MenuEntry[] }

function useCreating(): Creating {
  const { primary } = useAppBar()
  const contributed = useContributedNewEntries()
  return { primary, entries: contributed.filter((entry) => entry.kind !== 'separator') }
}

const allOf = ({ primary, entries }: Creating): MenuEntry[] => (primary ? [{ id: 'primary', label: primary.label, icon: primary.icon, disabled: primary.disabled, onSelect: primary.run }, ...entries] : entries)

export function CreateMenu({ short = false }: { short?: boolean }) {
  const t = useT()
  const all = allOf(useCreating())
  if (all.length === 0) return null
  return (
    <Menu
      align="end"
      entries={all}
      trigger={
        <Button variant="filled" icon={PlusIcon} square={short} aria-label={t('shell.new')}>
          {short ? null : t('shell.new')}
        </Button>
      }
    />
  )
}

const CORNER = 'absolute right-4 bottom-4 z-10'

export function RoundCreate() {
  const t = useT()
  const creating = useCreating()
  const { primary, entries } = creating
  const all = allOf(creating)
  if (all.length === 0) return null
  if (primary && entries.length === 0) return <RoundAction icon={primary.icon} label={primary.label} disabled={primary.disabled} onClick={primary.run} className={CORNER} />
  return <Menu align="end" entries={all} trigger={<RoundAction icon={PlusIcon} label={t('shell.new')} className={CORNER} />} />
}

export const useHasCreate = (): boolean => allOf(useCreating()).length > 0

function StripCreate({ primary, entries }: Creating) {
  const t = useT()
  const plus = <Button variant="filled" square icon={PlusIcon} aria-label={primary?.label ?? t('shell.new')} title={primary?.label} disabled={primary?.disabled} onClick={primary?.run} />
  if (!primary) return entries.length === 0 ? null : <div className="flex justify-center"><Menu entries={entries} trigger={plus} /></div>
  return (
    <div className="flex flex-col items-center gap-1">
      {plus}
      {entries.length === 0 ? null : <Menu entries={entries} trigger={<IconButton small icon={ChevronDownIcon} label={t('shell.new.more')} />} />}
    </div>
  )
}

export function SideCreate({ strip = false }: { strip?: boolean }) {
  const t = useT()
  const { primary, entries } = useCreating()
  if (strip) return <StripCreate primary={primary} entries={entries} />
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
  return <SplitAction icon={primary.icon} label={primary.label} disabled={primary.disabled} onClick={primary.run} entries={entries} />
}
