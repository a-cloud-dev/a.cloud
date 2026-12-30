import { useEffect, useEffectEvent } from 'react'
import type { TreeNode } from '@a-cloud/ui/check'
import type { PropsOf } from '@a-cloud/ui/contract'
import { Button, IconButton } from '@/ui/Button'
import { Empty } from '@/ui/Empty'
import { Switch } from '@/ui/Fields'
import { dismissSnackbar, notify } from '@/ui/dom/snackbar'
import { Menu, type MenuEntry } from '@/ui/Menu'
import { MenuButton } from '@/ui/MenuButton'
import { MenuDot } from '@/ui/MenuDot'
import { shownKeys } from '@/ui/fileBar/entries'
import { PLUGIN_ICON_GLYPHS } from '@/ui/pluginIcons'
import { useDraft } from './draft.ts'
import { linkOf } from './linkOf.ts'
import { sends, type PartProps } from './part.ts'
import { beginMenu } from './begin.tsx'
import { useBegin } from './useBegin.ts'
import type { Session } from './session.ts'
import { useCopy, type Copied } from './useCopy.ts'

type Item = PropsOf<'Menu'>['items'][number]
type BeginItem = Extract<Item, { begin: unknown }>
export type MenuItem = Exclude<Item, BeginItem>

export const isBegin = (item: Item): item is BeginItem => 'begin' in item

const leadOf = ({ icon, signal, signalLabel }: MenuItem) => (signal ? <MenuDot signal={signal} label={signalLabel} /> : icon && PLUGIN_ICON_GLYPHS[icon])

type Leads = { link?: (to: string | undefined) => string | null; begun?: (item: BeginItem) => MenuEntry[] }

export function menuEntries(props: Pick<PropsOf<'Menu'>, 'items'>, select: (item: MenuItem) => void, leads: Leads = {}): MenuEntry[] {
  return props.items.flatMap<MenuEntry>((item) => {
    const separator = item.separator ? [{ kind: 'separator' as const, id: `${item.id}:separator` }] : []
    if (isBegin(item)) {
      const entries = leads.begun?.(item) ?? []
      return entries.length > 0 ? [...separator, ...entries] : []
    }
    return [...separator, { id: item.id, label: item.label, icon: leadOf(item), submenu: item.items && menuEntries({ items: item.items }, select, leads), href: leads.link?.(item.to) ?? undefined, danger: item.danger, shortcut: shownKeys(item.keys), checked: item.checked, disabled: item.disabled, onSelect: () => select(item) }]
  })
}

export function chooseItem(session: Session, id: number, events: readonly string[], copy: (given: Copied) => Promise<void>) {
  return (item: MenuItem) => {
    if (item.copy !== undefined) void copy(item.copy)
    if (item.to !== undefined) return
    if (item.file) return events.includes('file') ? session.picks.ask({ ...item.file, node: id, label: item.label, tell: (files) => session.emit(id, 'file', { id: item.id, files }) }) : undefined
    if (events.includes('choose')) session.emit(id, 'choose', item.id)
  }
}

export function useChoices(session: Session, { id, events }: Pick<TreeNode, 'id' | 'events'>, items: Item[] = []): MenuEntry[] {
  const copy = useCopy(session)
  const { entries } = useBegin(session)
  return menuEntries({ items }, chooseItem(session, id, events, copy), { link: (to) => linkOf(session, to), begun: (item) => beginMenu(entries(item.id, item.begin)) })
}

export function RemoteMenu({ session, node }: PartProps<'Menu'>) {
  const { props } = node
  const entries = useChoices(session, node, props.items)
  if (entries.length === 0 && props.items.length > 0) return null
  const trigger = props.icon ? <IconButton icon={PLUGIN_ICON_GLYPHS[props.icon]} label={props.label} tip={false} /> : <MenuButton>{props.label}</MenuButton>
  return <Menu trigger={trigger} entries={entries} />
}

export function RemoteSwitch({ session, node }: PartProps<'Switch'>) {
  const { id, props, events } = node
  const listens = events.includes('change')
  const [checked, change] = useDraft(session, id, props.checked, listens)
  return (
    <label className="inline-flex min-h-control cursor-pointer items-center gap-2 text-sm">
      <Switch label={props.label} checked={checked} disabled={props.disabled || !listens} onChange={change} />
      {props.label}
    </label>
  )
}

export function RemoteEmpty({ node: { props }, children = [] }: PartProps<'Empty'>) {
  return <Empty title={props.title} body={props.body} icon={props.icon && PLUGIN_ICON_GLYPHS[props.icon]} action={children.length > 0 ? children : undefined} />
}

const lastShown = new Map<string, string>()
let told = 0

function tell(plugin: string, message: string, buttons: Pick<NonNullable<Parameters<typeof notify>[1]>, 'action' | 'second'>): string {
  const before = lastShown.get(plugin)
  if (before !== undefined) dismissSnackbar(before)
  const shown = `plugin:${plugin}:${(told += 1)}`
  lastShown.set(plugin, shown)
  notify(message, { ...buttons, id: shown })
  return shown
}

export function RemoteToast({ session, node }: PartProps<'Toast'>) {
  const { props } = node
  const { name, id: plugin } = session.plugin
  const buttonFor = (label: string | undefined, run: (() => void) | undefined) => (label !== undefined && run ? { label, run } : undefined)
  const action = buttonFor(props.action, sends(session, node)('action'))
  const second = buttonFor(props.second, sends(session, node)('second'))
  const hasAction = action !== undefined || second !== undefined
  const show = useEffectEvent(() => tell(plugin, `${name}: ${props.message}`, { action, second }))
  useEffect(() => {
    const shown = show()
    return hasAction ? () => dismissSnackbar(shown) : undefined
  }, [hasAction, props.message, props.action, props.second])
  return null
}

type PluginAction = NonNullable<PropsOf<'ListItem'>['actions']>[number]

export function ActionButton({ action, listens, onClick }: { action: PluginAction; listens: boolean; onClick: () => void }) {
  if (action.text !== undefined) return <Button variant="outlined" compact tone={action.danger ? 'danger' : 'default'} aria-label={action.label} aria-pressed={action.pressed} disabled={action.disabled || !listens} onClick={onClick}>{action.text}</Button>
  return (
    <IconButton
      small
      icon={PLUGIN_ICON_GLYPHS[action.icon]}
      filled={action.pressed}
      tone={action.pressed ? (action.icon === 'star' ? 'favorite' : 'standing') : 'default'}
      aria-pressed={action.pressed}
      label={action.label}
      disabled={action.disabled || !listens}
      className={action.danger ? 'text-destructive' : undefined}
      onClick={onClick}
    />
  )
}

type RowActions = { label: string; actions: NonNullable<PropsOf<'ListItem'>['actions']>; listens: boolean; send: (action: string) => void; beside?: number }

export function rowActions({ label, actions, listens, send, beside = 0 }: RowActions) {
  const button = (action: PluginAction) => <ActionButton key={action.id} action={action} listens={listens} onClick={() => send(action.id)} />
  const stays = (action: PluginAction) => action.pressed === true || action.text !== undefined
  const kept = actions.filter(stays)
  const always = actions.some((action) => action.text !== undefined)
  const revealed = actions.filter((action) => !stays(action))
  const entries = revealed.map<MenuEntry>((action) => ({ id: action.id, label: action.label, icon: PLUGIN_ICON_GLYPHS[action.icon], danger: action.danger, disabled: action.disabled || !listens, onSelect: () => send(action.id) }))
  return {
    kept: kept.length > 0 ? kept.map(button) : undefined,
    revealed: revealed.length > 0 ? revealed.map(button) : undefined,
    folded: revealed.length > 0 && (always || revealed.length + beside > 1) ? { label, entries, always } : undefined,
  }
}
