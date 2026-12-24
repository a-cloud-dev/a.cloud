import type { FileBarPlainItem, FileBarValue } from '@a-cloud/ui/filebar'
import { display } from '../hooks/hotkeys'
import { isApplePlatform } from '../hooks/platform'
import type { MenuEntry } from '../Menu'
import { PLUGIN_ICON_GLYPHS } from '../pluginIcons'
import type { BarAction } from './state'

type Values = ReadonlyMap<string, FileBarValue>
type Press = (id: string) => void

export const shownKeys = (keys: string | undefined): string | undefined => (keys === undefined ? undefined : display(keys, isApplePlatform()))

const SPOKEN: Partial<Record<string, string>> = { shift: 'Shift', alt: 'Alt', enter: 'Enter', escape: 'Escape', delete: 'Delete' }

export const spokenKeys = (keys: string | undefined): string | undefined =>
  keys
    ?.split('+')
    .map((part) => (part === 'mod' ? (isApplePlatform() ? 'Meta' : 'Control') : (SPOKEN[part] ?? part.toUpperCase())))
    .join('+')

export function itemEntries(items: readonly FileBarPlainItem[], values: Values, press: Press): MenuEntry[] {
  return items.flatMap<MenuEntry>((item) => {
    const { disabled, pressed } = values.get(item.id) ?? {}
    const entry: MenuEntry = { id: item.id, label: item.label, icon: item.icon && PLUGIN_ICON_GLYPHS[item.icon], shortcut: shownKeys(item.keys), danger: item.danger, disabled, checked: pressed, onSelect: () => press(item.id) }
    return item.separator ? [{ kind: 'separator', id: `${item.id}:separator` }, entry] : [entry]
  })
}

export function foldedEntries(actions: readonly BarAction[], values: Values, press: Press): MenuEntry[] {
  return actions.map((action) => {
    const { disabled, pressed, count } = values.get(action.id) ?? {}
    const face = { id: action.id, label: count ? `${action.label}, ${count}` : action.label, icon: action.icon && PLUGIN_ICON_GLYPHS[action.icon], danger: action.variant === 'danger', disabled }
    if (action.items) return { ...face, submenu: itemEntries(action.items, values, press) }
    return { ...face, checked: pressed, shortcut: shownKeys(action.keys), onSelect: () => press(action.id) }
  })
}
