import { describe, expect, test, vi } from 'vitest'
import { BoldIcon, ItalicIcon, Undo2Icon } from 'lucide-react'
import type { EditorAdapter } from '../adapter'
import type { MenuGroup } from '../engine/commands'
import type { CommandDescriptor } from '../engine/types'
import type { EditorLabels } from '../labels'
import { execute, isActionable, type Runner } from '../model/commandModel'
import { overflowEntries } from './EditorRibbon'

function command(id: string, label: string, location: string): CommandDescriptor {
  return { id, label, location, shortcut: '', params: '{}', enabled: true, disabledReason: null, replayable: true, localOnly: false }
}

const LABELS: EditorLabels = {
  menus: 'Menus',
  quickAccess: 'Quick access',
  formatting: 'Formatting',
  selectionFormatting: 'Selection formatting',
  paletteTitle: 'Commands',
  palettePlaceholder: 'Search',
  paletteEmpty: 'Empty',
  paletteOpen: 'Open',
  sidePanel: 'Panel',
  zoom: 'Zoom',
  zoomIn: 'Zoom in',
  zoomOut: 'Zoom out',
  pageOf: (page, total) => `${page}/${total}`,
  words: (count) => `${count}`,
  context: 'Document',
  command: (_id, fallback) => fallback,
  group: (name) => name,
  tab: (name) => name,
  loading: 'Loading',
  more: 'More',
  trapped: 'Error',
  recover: 'Recover',
  undoShared: 'Undo',
}

function makeRunner(): Runner {
  const adapter: EditorAdapter = {
    kind: 'document',
    queries: {},
    tabs: ['Home'],
    groupOrder: { Home: ['Font', 'Paragraph', 'Styles'] },
    quick: [{ id: 'edit.undo', icon: Undo2Icon }],
    icons: { 'format.bold': BoldIcon, 'format.italic': ItalicIcon },
    zoom: { min: 0.5, max: 2, steps: [1], initial: 1, phone: 1 },
    checked: () => false,
    tabExtras: {},
    extraWidth: 0,
    panelCommands: {},
    context: [],
  }
  return {
    run: vi.fn(),
    readOnly: false,
    format: {},
    adapter,
    openPanel: vi.fn(),
    labels: LABELS,
    collab: false,
  }
}

describe('EditorRibbon overflow consolidation', () => {
  test('collects non-icon group commands and hidden groups into one unified overflow menu', () => {
    const runner = makeRunner()
    const shown: MenuGroup[] = [
      {
        name: 'Font',
        commands: [command('format.bold', 'Bold', 'Home › Font'), command('format.smallCaps', 'Small caps', 'Home › Font')],
      },
      {
        name: 'Paragraph',
        commands: [command('format.italic', 'Italic', 'Home › Paragraph'), command('format.widowControl', 'Widow control', 'Home › Paragraph')],
      },
    ]
    const hidden: MenuGroup[] = [
      {
        name: 'Styles',
        commands: [command('format.extraA', 'Extra A', 'Home › Styles'), command('format.extraB', 'Extra B', 'Home › Styles')],
      },
    ]
    const entries = overflowEntries(shown, hidden, runner, false)
    expect(entries.map((entry) => ('label' in entry ? entry.label : ''))).toEqual(['Font', 'Paragraph', 'Styles'])
  })

  test('flattens overflow when only a single group has remaining commands', () => {
    const runner = makeRunner()
    const shown: MenuGroup[] = [
      {
        name: 'Font',
        commands: [command('format.bold', 'Bold', 'Home › Font'), command('format.smallCaps', 'Small caps', 'Home › Font')],
      },
    ]
    const entries = overflowEntries(shown, [], runner, false)
    expect(entries).toHaveLength(1)
    expect(entries[0]).toMatchObject({ id: 'format.smallCaps', label: 'Small caps' })
  })
})

test('routes only explicitly mapped parameter commands to their panel', () => {
  const runner = makeRunner()
  const sort = { ...command('data.sort', 'Custom Sort', 'Data › Sort'), params: '{"keys":[]}' }
  expect(isActionable(sort, runner.adapter)).toBe(false)
  const adapter = { ...runner.adapter, panelCommands: { 'data.sort': 'sort-panel' } }
  expect(isActionable(sort, adapter)).toBe(false)
  const optedIn = { ...adapter, parameterPanels: ['data.sort'] }
  expect(isActionable(sort, optedIn)).toBe(true)
  execute({ ...runner, adapter: optedIn }, sort)()
  expect(runner.openPanel).toHaveBeenCalledWith('sort-panel')
  expect(runner.run).not.toHaveBeenCalled()
})
