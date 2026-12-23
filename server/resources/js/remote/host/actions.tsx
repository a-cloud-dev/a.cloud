import type { ReactNode } from 'react'
import type { PropsOf } from '@a-cloud/ui/contract'
import { useT } from '@/i18n'
import { Button, IconButton } from '@/ui/Button'
import { Empty } from '@/ui/Empty'
import { Switch } from '@/ui/Fields'
import { copyLink, copyText } from '@/ui/hooks/clipboard'
import { notify, notifyError } from '@/ui/hooks/snackbar'
import { useLoadOnChange } from '@/ui/hooks/useLoadOnChange'
import { Menu, type MenuEntry } from '@/ui/Menu'
import { PLUGIN_ICON_GLYPHS } from '@/ui/pluginIcons'
import { useDraft } from './draft.ts'
import type { Session } from './session.ts'

type Bound<K extends 'Menu' | 'Switch'> = { session: Session; id: number; props: PropsOf<K>; events: readonly string[] }
type MenuItem = PropsOf<'Menu'>['items'][number]

export function RemoteMenu({ session, id, props, events }: Bound<'Menu'>) {
  const t = useT()
  const copyAddress = async (address: string) => {
    const path = session.link(address)
    if (path !== null && (await copyLink(path))) notify(t('plugin.link.copied'))
    else notifyError(t('plugin.link.failed'))
  }
  const copyValue = async (value: string) => {
    if (await copyText(value)) notify(t('plugin.value.copied'))
    else notifyError(t('plugin.value.failed'))
  }
  const copy = (given: string) => (given.startsWith('/') ? copyAddress(given) : copyValue(given))
  const select = (item: MenuItem) => {
    if (item.copy !== undefined) void copy(item.copy)
    if (events.includes('choose')) session.emit(id, 'choose', item.id)
  }
  const entries = props.items.flatMap<MenuEntry>((item) => [
    ...(item.separator ? [{ kind: 'separator' as const, id: `${item.id}:separator` }] : []),
    { id: item.id, label: item.label, icon: item.icon && PLUGIN_ICON_GLYPHS[item.icon], danger: item.danger, checked: item.checked, disabled: item.disabled, onSelect: () => select(item) },
  ])
  const trigger = props.icon ? <IconButton icon={PLUGIN_ICON_GLYPHS[props.icon]} label={props.label} tip={false} /> : <Button variant="outlined">{props.label}</Button>
  return <Menu trigger={trigger} entries={entries} />
}

export function RemoteSwitch({ session, id, props, events }: Bound<'Switch'>) {
  const listens = events.includes('change')
  const [checked, change] = useDraft(session, id, props.checked, listens)
  return (
    <label className="inline-flex min-h-control cursor-pointer items-center gap-2 text-sm">
      <Switch label={props.label} checked={checked} disabled={props.disabled || !listens} onChange={change} />
      {props.label}
    </label>
  )
}

export function RemoteEmpty({ props, children }: { props: PropsOf<'Empty'>; children: ReactNode[] }) {
  return <Empty title={props.title} body={props.body} icon={props.icon && PLUGIN_ICON_GLYPHS[props.icon]} action={children.length > 0 ? children : undefined} />
}

export function RemoteToast({ session, id, props, events }: { session: Session; id: number; props: PropsOf<'Toast'>; events: readonly string[] }) {
  const { name, id: plugin } = session.plugin
  const action = props.action && events.includes('action') ? { label: props.action, run: () => void session.emit(id, 'action', null) } : undefined
  useLoadOnChange(props.message, () => notify(`${name}: ${props.message}`, { id: `plugin:${plugin}`, action }))
  return null
}

export type PluginAction = NonNullable<PropsOf<'ListItem'>['actions']>[number]

export function ActionButton({ action, listens, onClick }: { action: PluginAction; listens: boolean; onClick: () => void }) {
  return (
    <IconButton
      small
      icon={PLUGIN_ICON_GLYPHS[action.icon]}
      filled={action.pressed}
      aria-pressed={action.pressed}
      label={action.label}
      disabled={action.disabled || !listens}
      className={action.danger ? 'text-destructive' : undefined}
      onClick={onClick}
    />
  )
}

type RowActions = { session: Session; id: number; label: string; actions: NonNullable<PropsOf<'ListItem'>['actions']>; events: readonly string[] }

export function rowActions({ session, id, label, actions, events }: RowActions) {
  const listens = events.includes('action')
  const send = (action: string) => void session.emit(id, 'action', action)
  const button = (action: PluginAction) => <ActionButton key={action.id} action={action} listens={listens} onClick={() => send(action.id)} />
  const kept = actions.filter((action) => action.pressed)
  const revealed = actions.filter((action) => !action.pressed)
  const entries = revealed.map<MenuEntry>((action) => ({ id: action.id, label: action.label, icon: PLUGIN_ICON_GLYPHS[action.icon], danger: action.danger, disabled: action.disabled || !listens, onSelect: () => send(action.id) }))
  return {
    kept: kept.length > 0 ? kept.map(button) : undefined,
    revealed: revealed.length > 0 ? revealed.map(button) : undefined,
    folded: revealed.length > 1 ? { label, entries } : undefined,
  }
}
