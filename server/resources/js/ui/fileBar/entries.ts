import { createElement } from 'react'
import type { FileBarValue } from '@a-cloud/ui/filebar'
import { display } from '../hotkeys'
import { isApplePlatform } from '../dom/platform'
import type { MenuEntry, MenuItemEntry } from '../Menu'
import { MenuDot } from '../MenuDot'
import { PLUGIN_ICON_GLYPHS } from '../pluginIcons'
import type { BarAction, BarItem } from './state'

type Values = ReadonlyMap<string, FileBarValue>
type Press = (id: string) => void

export const shownKeys = (keys: string | undefined): string | undefined => (keys === undefined ? undefined : display(keys, isApplePlatform()))

const SPOKEN: Partial<Record<string, string>> = { shift: 'Shift', alt: 'Alt', enter: 'Enter', escape: 'Escape', delete: 'Delete' }

export const spokenKeys = (keys: string | undefined): string | undefined =>
  keys
    ?.split('+')
    .map((part) => (part === 'mod' ? (isApplePlatform() ? 'Meta' : 'Control') : (SPOKEN[part] ?? part.toUpperCase())))
    .join('+')

const leadOf = ({ icon, signal, signalLabel }: BarItem) => (signal ? createElement(MenuDot, { signal, label: signalLabel }) : icon && PLUGIN_ICON_GLYPHS[icon])

function itemEntry(item: BarItem, values: Values, press: Press): MenuItemEntry {
  const { disabled, pressed } = values.get(item.id) ?? {}
  const face = { id: item.id, label: item.label, icon: leadOf(item), danger: item.danger, disabled }
  if (item.items) return { ...face, submenu: itemEntries(item.items, values, press) }
  return { ...face, href: item.href, shortcut: shownKeys(item.keys), checked: pressed, onSelect: () => press(item.id) }
}

export function itemEntries(items: readonly BarItem[], values: Values, press: Press): MenuEntry[] {
  return items.flatMap<MenuEntry>((item) => [...(item.separator ? [separator(item.id)] : []), itemEntry(item, values, press)])
}

const separator = (id: string): MenuEntry => ({ kind: 'separator', id: `${id}:separator` })

const isDangerous = (entry: MenuEntry) => 'danger' in entry && entry.danger === true

function dangerLast(entries: readonly MenuEntry[]): MenuEntry[] {
  const kept = entries.filter((entry) => !isDangerous(entry))
  const dangerous = entries.filter(isDangerous)
  const tidy = kept.filter((entry, at) => entry.kind !== 'separator' || (at > 0 && at < kept.length - 1 && kept[at - 1]?.kind !== 'separator'))
  return tidy.length > 0 && dangerous.length > 0 ? [...tidy, separator('danger'), ...dangerous] : [...tidy, ...dangerous]
}

export function foldedEntries(actions: readonly BarAction[], values: Values, press: Press): MenuEntry[] {
  const entries = actions.flatMap<MenuEntry>((action, at) => {
    const { disabled, pressed, count } = values.get(action.id) ?? {}
    const face = { id: action.id, label: count ? `${action.label}, ${count}` : action.label, icon: action.icon && PLUGIN_ICON_GLYPHS[action.icon], danger: action.variant === 'danger', disabled }
    if (action.items && action.icon === 'more') return [...(at > 0 ? [separator(action.id)] : []), ...itemEntries(action.items, values, press)]
    if (action.items) return [{ ...face, submenu: itemEntries(action.items, values, press) }]
    return [{ ...face, checked: pressed, shortcut: shownKeys(action.keys), onSelect: () => press(action.id) }]
  })
  return actions.some((action) => action.items && action.icon === 'more') ? dangerLast(entries) : entries
}
