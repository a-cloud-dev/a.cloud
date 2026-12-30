import { use, useState, type ReactElement, type ReactNode } from 'react'
import { ExpandButton } from './StateButtons'
import { IconButton } from './Button'
import { Checkbox as CheckboxBase } from './shadcn/checkbox'
import { Menu, type MenuEntry } from './Menu'
import { NavItem, navItemClass } from './NavItem'
import { NavSection } from './kit/NavSection'
import { InStrip } from './navStrip'
import { IN_REACH } from './StripItem'
import { Tooltip } from './kit/Tooltip'
import { nameWhenCut } from './dom/nameWhenCut'
import { cn } from './shadcn/utils'
import type { Signal } from './theme/signal'
import { glyph, type LucideIcon } from './Icon'
import { EllipsisVerticalIcon, PlusIcon } from 'lucide-react'

export type SideEntry = {
  id: string
  label: string
  icon: LucideIcon | ReactElement
  href?: string
  active?: boolean
  count?: number | null
  menu?: readonly MenuEntry[]
  editor?: ReactNode
  below?: ReactNode
  check?: { checked: boolean; onChange: (checked: boolean) => void }
}

type Props = {
  title?: string
  items: readonly SideEntry[]
  add?: { label: string; onClick: () => void }
  adding?: ReactNode
  collapsible?: boolean
  empty?: ReactNode
}

type Ticked = Pick<SideEntry, 'label' | 'count' | 'check'> & { icon?: SideEntry['icon']; signal?: Signal }

function CheckRow({ entry, hasSign }: { entry: Ticked; hasSign: boolean }) {
  return (
    <label data-slot="nav-item" className={cn(navItemClass, 'cursor-pointer', hasSign && 'pr-16')}>
      <CheckboxBase checked={entry.check?.checked} onCheckedChange={(next) => entry.check?.onChange(next === true)} aria-label={entry.label} signal={entry.signal} />
      {entry.icon ? glyph(entry.icon, 16) : null}
      <span onPointerEnter={(event) => nameWhenCut(event.currentTarget, entry.label)} className="flex-1 truncate">{entry.label}</span>
      {entry.count ? <span className="text-xs text-subtle tabular-nums">{entry.count}</span> : null}
    </label>
  )
}

type TickProps = Ticked & { check: NonNullable<SideEntry['check']>; trailing?: ReactNode; sign?: ReactNode }

const PAST_MENU = 34

function StripTick({ label, icon, signal, check, trailing: after, sign }: TickProps) {
  return (
    <div data-slot="nav-item" className="group/nav flex w-full flex-wrap items-center justify-center">
      <Tooltip label={label} placement="right" distance={after ? PAST_MENU : undefined}>
        <label className="flex size-7 cursor-pointer items-center justify-center gap-1 rounded-md hover:bg-accent">
          <CheckboxBase checked={check.checked} onCheckedChange={(next) => check.onChange(next === true)} aria-label={label} signal={signal} />
          {icon ? glyph(icon, 16) : null}
        </label>
      </Tooltip>
      {after ? <div className={IN_REACH}>{after}</div> : null}
      {sign}
    </div>
  )
}

export function TickItem({ trailing: after, sign, ...entry }: TickProps) {
  if (use(InStrip)) return <StripTick {...entry} trailing={after} sign={sign} />
  return (
    <div className="group/nav relative">
      <CheckRow entry={entry} hasSign={sign !== undefined} />
      {sign ? <div className={cn('absolute top-1/2 -translate-y-1/2', after ? 'right-8' : 'right-0.5')}>{sign}</div> : null}
      {after ? <div className="absolute top-1/2 right-0.5 -translate-y-1/2 md:opacity-0 md:group-focus-within/nav:opacity-100 md:group-hover/nav:opacity-100">{after}</div> : null}
    </div>
  )
}

function trailing(entry: SideEntry): ReactNode {
  if (!entry.menu || entry.menu.length === 0) return undefined
  return <Menu align="end" trigger={<IconButton small icon={EllipsisVerticalIcon} label={entry.label} />} entries={entry.menu} />
}

function Line({ entry }: { entry: SideEntry }) {
  if (entry.editor) return <div className="flex py-0.5">{entry.editor}</div>
  if (entry.check) {
    return <TickItem label={entry.label} icon={entry.icon} count={entry.count} check={entry.check} trailing={trailing(entry)} />
  }
  return <NavItem href={entry.href ?? '#'} icon={entry.icon} label={entry.label} active={entry.active ?? false} count={entry.count} trailing={trailing(entry)} prefetch={false} />
}

function Row({ entry }: { entry: SideEntry }) {
  return (
    <>
      <Line entry={entry} />
      {entry.below}
    </>
  )
}

export function SideList({ title, items, add, adding, collapsible = false, empty }: Props) {
  const [open, setOpen] = useState(true)
  const shown = !collapsible || open
  const action = (
    <span className="flex items-center">
      {add ? <IconButton small icon={PlusIcon} label={add.label} onClick={add.onClick} /> : null}
      {collapsible ? (
        <ExpandButton open={open} label={title ?? ''} onClick={() => setOpen(!open)} />
      ) : null}
    </span>
  )
  return (
    <NavSection title={title} action={add || collapsible ? action : undefined}>
      {adding ? <div className="flex py-0.5">{adding}</div> : null}
      {shown ? (items.length > 0 ? items.map((entry) => <Row key={entry.id} entry={entry} />) : empty) : null}
    </NavSection>
  )
}
