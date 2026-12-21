import type { MenuEntry } from '@/ui/Menu'
import type { PaletteGroup, PaletteItem } from '@/ui/CommandPalette'
import { buildMenu, type MenuGroup, type MenuTab } from '../engine/commands'
import type { CommandDescriptor } from '../engine/types'
import type { EditorAdapter } from '../adapter'
import type { FormatState } from './formatState'
import type { EditorLabels } from '../labels'

export type Runner = {
  run: (id: string, params?: unknown) => void
  readOnly: boolean
  format: FormatState
  adapter: EditorAdapter
  openPanel: (panel: string) => void
  labels: EditorLabels
  collab: boolean
}

const KEY = /"(\w+)"(\?)?\s*:/g

export function needsParams(command: CommandDescriptor): boolean {
  for (const match of command.params.matchAll(KEY)) if (match[2] !== '?') return true
  return false
}

const SILENT = /dialog|pane$|^font\.|^tools\.|^view\.state|^layout\.section$|^format\.state$/i

export function isPlain(command: CommandDescriptor): boolean {
  return !needsParams(command) && !SILENT.test(command.id)
}

export function isActionable(command: CommandDescriptor, adapter: EditorAdapter): boolean {
  return isPlain(command) || (adapter.parameterPanels?.includes(command.id) === true && adapter.panelCommands[command.id] !== undefined)
}

export function isBlocked(command: CommandDescriptor, readOnly: boolean, collab = false): boolean {
  return !command.enabled || (readOnly && command.replayable) || (collab && command.replayable && command.collab === 'local')
}

export function shortcutLabel(command: CommandDescriptor, apple: boolean): string | undefined {
  const first = command.shortcut.split(' / ')[0]
  if (!first) return undefined
  return apple ? first.replace('Mod+', '⌘').replace('Alt+', '⌥').replace('Shift+', '⇧') : first.replace('Mod+', 'Ctrl+')
}

export function execute(runner: Runner, command: CommandDescriptor): () => void {
  const panel = runner.adapter.panelCommands[command.id]
  return () => (panel ? runner.openPanel(panel) : runner.run(command.id, {}))
}

export function entryFor(command: CommandDescriptor, runner: Runner, apple: boolean): MenuEntry {
  const icon = runner.adapter.icons[command.id]
  const checked = runner.adapter.checked(runner.format, command.id)
  return {
    id: command.id,
    label: runner.labels.command(command.id, command.label),
    icon,
    checked,
    shortcut: shortcutLabel(command, apple),
    disabled: isBlocked(command, runner.readOnly, runner.collab),
    onSelect: execute(runner, command),
  }
}

function groupEntry(group: MenuGroup, tab: string, runner: Runner, apple: boolean): MenuEntry | null {
  const items = group.commands.filter((command) => isActionable(command, runner.adapter))
  if (items.length === 0) return null
  return {
    id: `${tab}:${group.name}`,
    label: runner.labels.group(group.name),
    submenu: items.map((command) => entryFor(command, runner, apple)),
  }
}

export function tabEntries(tab: MenuTab, runner: Runner, apple: boolean): MenuEntry[] {
  return tab.groups.flatMap((group) => {
    const entry = groupEntry(group, tab.name, runner, apple)
    return entry ? [entry] : []
  })
}

export function menuTabs(commands: readonly CommandDescriptor[], adapter: EditorAdapter): MenuTab[] {
  const subgroups = adapter.ribbonSubgroups
  const ribbonCommands = subgroups ? commands.map((command) => {
    const [tab, , subgroup] = command.location.split('›').map((part) => part.trim())
    return subgroup && subgroups.includes(subgroup) ? { ...command, location: `${tab} › ${subgroup}` } : command
  }) : commands
  return buildMenu(ribbonCommands, adapter.tabs, adapter.groupOrder)
}

function shownOf(command: CommandDescriptor, runner: Runner): string {
  return runner.labels.command(command.id, command.label)
}

function matches(command: CommandDescriptor, shown: string, words: readonly string[]): boolean {
  const haystack = `${shown} ${command.label} ${command.location} ${command.id}`.toLowerCase()
  return words.every((word) => haystack.includes(word))
}

function score(shown: string, query: string): number {
  const label = shown.toLowerCase()
  if (label === query) return 0
  if (label.startsWith(query)) return 1
  return label.includes(query) ? 2 : 3
}

const LIMIT = 60

export function paletteGroups(commands: readonly CommandDescriptor[], query: string, runner: Runner, apple: boolean): PaletteGroup[] {
  const text = query.trim().toLowerCase()
  const words = text.split(/\s+/).filter(Boolean)
  const tabs = runner.adapter.tabs
  const found = commands
    .filter((command) => isActionable(command, runner.adapter) && tabs.includes(command.location.split('›')[0]?.trim() ?? ''))
    .filter((command) => !isBlocked(command, runner.readOnly, runner.collab) && matches(command, shownOf(command, runner), words))
    .sort((a, b) => score(shownOf(a, runner), text) - score(shownOf(b, runner), text) || shownOf(a, runner).localeCompare(shownOf(b, runner)))
    .slice(0, LIMIT)
  const byTab = new Map<string, PaletteItem[]>()
  for (const command of found) {
    const tab = command.location.split('›')[0]?.trim() ?? ''
    const items = byTab.get(tab) ?? []
    items.push({ id: command.id, label: shownOf(command, runner), hint: shortcutLabel(command, apple) ?? runner.labels.group(command.location.split('›')[1]?.trim() ?? ''), icon: runner.adapter.icons[command.id], onSelect: execute(runner, command) })
    byTab.set(tab, items)
  }
  return [...byTab].map(([tab, items]) => ({ id: tab, heading: runner.labels.tab(tab), items }))
}
