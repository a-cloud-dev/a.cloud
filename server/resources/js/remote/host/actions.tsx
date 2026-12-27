import { useEffect, useEffectEvent } from 'react'
import type { PropsOf } from '@a-cloud/ui/contract'
import { Button, IconButton } from '@/ui/Button'
import { Empty } from '@/ui/Empty'
import { Switch } from '@/ui/Fields'
import { dismissSnackbar, notify } from '@/ui/dom/snackbar'
import { Menu, type MenuEntry } from '@/ui/Menu'
import { PLUGIN_ICON_GLYPHS } from '@/ui/pluginIcons'
import { useDraft } from './draft.ts'
import { sends, type PartProps } from './part.ts'
import type { Session } from './session.ts'
import { useCopy } from './useCopy.ts'

type MenuItem = PropsOf<'Menu'>['items'][number]

export function menuEntries(props: Pick<PropsOf<'Menu'>, 'items'>, select: (item: MenuItem) => void): MenuEntry[] {
  return props.items.flatMap<MenuEntry>((item) => [
    ...(item.separator ? [{ kind: 'separator' as const, id: `${item.id}:separator` }] : []),
    { id: item.id, label: item.label, icon: item.icon && PLUGIN_ICON_GLYPHS[item.icon], danger: item.danger, checked: item.checked, disabled: item.disabled, onSelect: () => select(item) },
  ])
}

export function chooseItem(session: Session, id: number, events: readonly string[], copy: (given: string) => Promise<void>) {
  return (item: MenuItem) => {
    if (item.copy !== undefined) void copy(item.copy)
    if (events.includes('choose')) session.emit(id, 'choose', item.id)
  }
}

export function RemoteMenu({ session, node }: PartProps<'Menu'>) {
  const { id, props, events } = node
  const copy = useCopy(session)
  const entries = menuEntries(props, chooseItem(session, id, events, copy))
  const trigger = props.icon ? <IconButton icon={PLUGIN_ICON_GLYPHS[props.icon]} label={props.label} tip={false} /> : <Button variant="outlined">{props.label}</Button>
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

export function RemoteToast({ session, node }: PartProps<'Toast'>) {
  const { props } = node
  const { name, id: plugin } = session.plugin
  const run = sends(session, node)('action')
  const action = props.action && run ? { label: props.action, run } : undefined
  const shown = `plugin:${plugin}`
  const hasAction = action !== undefined
  const show = useEffectEvent(() => notify(`${name}: ${props.message}`, { id: shown, action }))
  useEffect(() => void show(), [props.message])
  useEffect(() => (hasAction ? () => dismissSnackbar(shown) : undefined), [hasAction, props.action, shown])
  return null
}

type PluginAction = NonNullable<PropsOf<'ListItem'>['actions']>[number]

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

type RowActions = { label: string; actions: NonNullable<PropsOf<'ListItem'>['actions']>; listens: boolean; send: (action: string) => void }

export function rowActions({ label, actions, listens, send }: RowActions) {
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
