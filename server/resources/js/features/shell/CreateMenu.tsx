import { useState } from 'react'
import { ChevronDownIcon, PlusIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { Button, IconButton } from '@/ui/Button'
import { useAppBar, type AppPrimary } from '@/ui/appBar'
import { useContributedNewEntries } from '@/ui/newEntries'
import { Menu, type MenuEntry } from '@/ui/Menu'
import { RoundAction } from '@/ui/RoundAction'
import { SplitAction } from '@/ui/SplitAction'
import { useScrollAway } from '@/ui/useScrollAway'

type Creating = { label: string; primary: AppPrimary | null; entries: readonly MenuEntry[]; all: readonly MenuEntry[] }

function useCreating(): Creating {
  const t = useT()
  const { primary: main } = useAppBar()
  const kinds = main?.entries
  const primary = kinds ? null : main
  const entries = [...(kinds ?? []), ...useContributedNewEntries().filter((entry) => entry.kind !== 'separator')]
  const all = primary ? [{ id: 'primary', label: primary.label, icon: primary.icon, disabled: primary.disabled, onSelect: primary.run }, ...entries] : entries
  return { label: kinds && main ? main.label : t('shell.new'), primary, entries, all }
}

export function CreateMenu({ short = false }: { short?: boolean }) {
  const { label, all } = useCreating()
  if (all.length === 0) return null
  return (
    <Menu
      align="end"
      entries={all}
      trigger={
        <Button variant="filled" icon={PlusIcon} square={short} aria-label={label}>
          {short ? null : label}
        </Button>
      }
    />
  )
}

export function RoundCreate() {
  const { label, primary, entries, all } = useCreating()
  const [held, setHeld] = useState(false)
  const { away, show } = useScrollAway()
  if (all.length === 0) return null
  const isOne = primary !== null && entries.length === 0
  const round = <RoundAction away={away && !held} onFocus={() => { show(); setHeld(true) }} onBlur={() => setHeld(false)} icon={isOne ? primary.icon : PlusIcon} label={isOne ? primary.label : label} disabled={isOne && primary.disabled} onClick={isOne ? primary.run : undefined} className="absolute right-4 bottom-4 z-10" />
  return isOne ? round : <Menu align="end" entries={all} trigger={round} />
}

export const useHasCreate = (): boolean => useCreating().all.length > 0

export function SideCreate({ strip = false }: { strip?: boolean }) {
  const t = useT()
  const { label, primary, entries, all } = useCreating()
  if (all.length === 0) return null
  if (primary && !strip) return <SplitAction icon={primary.icon} label={primary.label} disabled={primary.disabled} onClick={primary.run} entries={entries} />
  const name = primary?.label ?? label
  const button = (
    <Button variant="filled" icon={PlusIcon} square={strip} align="start" block={!strip} aria-label={name} title={primary?.label} disabled={primary?.disabled} onClick={primary?.run}>
      {strip ? null : name}
    </Button>
  )
  const created = primary ? button : <Menu entries={entries} trigger={button} />
  if (!strip) return created
  return (
    <div className="flex flex-col items-center gap-1">
      {created}
      {primary && entries.length > 0 ? <Menu entries={entries} trigger={<IconButton small icon={ChevronDownIcon} label={t('shell.new.more')} />} /> : null}
    </div>
  )
}
