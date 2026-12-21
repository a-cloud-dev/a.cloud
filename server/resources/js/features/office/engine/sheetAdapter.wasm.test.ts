import { beforeAll, describe, expect, test } from 'vitest'
import type { EngineSession } from '@/ui/editor/engine/session'
import { entryFor, isPlain, menuTabs, needsParams, paletteGroups, type Runner } from '@/ui/editor/model/commandModel'
import { FormatStore } from '@/ui/editor/model/formatState'
import { spreadsheetAdapter } from './adapters/spreadsheet'
import { windowOf } from './adapters/realKind'
import { openSheet, sheetWasmBuilt } from './adapters/spreadsheet/realSheet'
import { labelsFor } from './labels'

describe.skipIf(!sheetWasmBuilt)('the grid adapter on the real gridcraft engine', () => {
  let session: EngineSession
  let ran: string[]
  const runner = (readOnly: boolean): Runner => ({
    run: (id) => {
      ran.push(id)
    },
    readOnly,
    collab: false,
    format: {},
    adapter: spreadsheetAdapter,
    openPanel: () => undefined,
    labels: labelsFor('en'),
  })
  beforeAll(async () => {
    session = await openSheet()
  })

  test('commands with required parameters stay out of menus and optional ones stay in', () => {
    const byId = (id: string) => {
      const found = session.commands().find((command) => command.id === id)
      if (!found) throw new Error(id)
      return found
    }
    expect(needsParams(byId('cell.set'))).toBe(true)
    expect(needsParams(byId('home.numberFormat'))).toBe(true)
    expect(isPlain(byId('home.bold'))).toBe(true)
    expect(isPlain(byId('edit.copy'))).toBe(true)
  })

  test('the tabs come from the engine, Home with its Font group holding Bold', () => {
    ran = []
    const tabs = menuTabs(session.commands(), spreadsheetAdapter)
    expect(tabs.map((tab) => tab.name)).toEqual(['Home', 'Insert', 'Formulas', 'Data', 'Review', 'View'])
    const home = tabs.find((tab) => tab.name === 'Home')
    const bold = home?.groups.find((group) => group.name === 'Font')?.commands.find((command) => command.id === 'home.bold')
    if (!bold) throw new Error('no Bold')
    expect(bold.shortcut).toBe('Mod+B')
    entryFor(bold, runner(false), false)
  })

  test('Home groups the native Find and Replace commands under Find & Select', () => {
    const home = menuTabs(session.commands(), spreadsheetAdapter).find(({ name }) => name === 'Home')
    const find = home?.groups.find(({ name }) => name === 'Find & Select')
    expect(find?.commands.map(({ id }) => id)).toEqual(expect.arrayContaining(['edit.find', 'edit.replace']))
    expect(home?.groups[0]).toBe(find)
  })

  test('read only blocks commands that change the workbook and keeps the rest', () => {
    const commands = session.commands()
    const bold = commands.find((c) => c.id === 'home.bold')
    const copy = commands.find((c) => c.id === 'edit.copy')
    if (!bold || !copy) throw new Error('missing commands')
    expect(entryFor(bold, runner(true), false)).toMatchObject({ disabled: true })
    expect(entryFor(copy, runner(true), false)).toMatchObject({ disabled: false })
  })

  test('the palette finds a command by its label and shows the shortcut', () => {
    const groups = paletteGroups(session.commands(), 'freeze panes', runner(false), false)
    expect(groups.flatMap((group) => group.items).some((item) => item.id === 'view.freezePanes')).toBe(true)
    expect(paletteGroups(session.commands(), 'zzzzqq', runner(false), false)).toEqual([])
  })

  test('every command of the toolbar and the context menu exists in the engine', () => {
    const ids = new Set(session.commands().map((command) => command.id))
    for (const tool of spreadsheetAdapter.quick) expect(ids.has(tool.id), tool.id).toBe(true)
    for (const id of spreadsheetAdapter.context) expect(ids.has(id), id).toBe(true)
  })

  test('the toolbar state follows the style of the active cell', async () => {
    const store = new FormatStore(session, spreadsheetAdapter.queries, (run) => {
      run()
      return () => undefined
    })
    const off = store.subscribe(() => undefined)
    await session.run('selection.set', { range: 'A1' })
    await store.settled()
    expect(spreadsheetAdapter.checked(store.get(), 'home.bold')).toBe(false)
    await session.run('home.bold', { on: true })
    await store.settled()
    expect(spreadsheetAdapter.checked(store.get(), 'home.bold')).toBe(true)
    await session.run('home.alignRight')
    await store.settled()
    expect(spreadsheetAdapter.checked(store.get(), 'home.alignRight')).toBe(true)
    expect(spreadsheetAdapter.checked(store.get(), 'home.alignLeft')).toBe(false)
    off()
  })

  test('editing through the session recalculates, undoes and saves a workbook that opens again', async () => {
    type Cells = { cells: { r: number; c: number; t: string }[] }
    const total = (view: Cells, row: number) => view.cells.find((cell) => cell.r === row && cell.c === 3)?.t
    await session.run('cell.set', { cell: 'B2', input: '10' })
    expect(total(await windowOf<Cells>(session, {}), 1)).toBe('15')
    await session.undo()
    expect(total(await windowOf<Cells>(session, {}), 1)).toBe('6')
    const saved = await session.save('xlsx')
    expect(saved.byteLength).toBeGreaterThan(1000)
    const again = await openSheet('again.xlsx', saved)
    expect(total(await windowOf<Cells>(again, {}), 3)).toBe('20.5')
  })
})
