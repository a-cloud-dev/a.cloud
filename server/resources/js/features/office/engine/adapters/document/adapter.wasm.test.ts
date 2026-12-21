import { beforeAll, describe, expect, test } from 'vitest'
import type { EngineSession } from '@/ui/editor/engine/session'
import { openCorpus, wasmBuilt } from '@/ui/editor/testing/realEngine'
import { entryFor, isPlain, menuTabs, needsParams, paletteGroups, tabEntries, type Runner } from '@/ui/editor/model/commandModel'
import type { EditorLabels } from '@/ui/editor/labels'
import { FormatStore } from '@/ui/editor/model/formatState'
import { documentAdapter } from '.'

const ENGLISH: EditorLabels = {
  menus: '', quickAccess: '', formatting: '', selectionFormatting: '', paletteTitle: '', palettePlaceholder: '', paletteEmpty: '', paletteOpen: '', sidePanel: '', zoom: '', zoomIn: '', zoomOut: '', context: '', loading: '', more: '', trapped: '', recover: '', undoShared: '',
  pageOf: (page, total) => `${page}/${total}`,
  words: (count) => String(count),
  command: (_id, fallback) => fallback,
  group: (name) => name,
  tab: (name) => name,
}

describe.skipIf(!wasmBuilt)('menus and palette generated from the commands of the real engine', () => {
  let session: EngineSession
  let ran: string[]
  const runner = (readOnly: boolean): Runner => ({
    run: (id) => {
      ran.push(id)
    },
    readOnly,
    format: {},
    adapter: documentAdapter,
    openPanel: (panel) => {
      ran.push(`panel:${panel}`)
    },
    labels: ENGLISH,
    collab: false,
  })
  beforeAll(async () => {
    session = await openCorpus()
  })

  test('commands that need parameters stay out of menus, optional ones stay in', async () => {
    const byId = (id: string) => {
      const found = session.commands().find((command) => command.id === id)
      if (!found) throw new Error(id)
      return found
    }
    expect(needsParams(byId('format.size'))).toBe(true)
    expect(isPlain(byId('format.bold'))).toBe(true)
    expect(isPlain(byId('format.fontDialog'))).toBe(false)
  })

  test('the tabs follow the adapter, with Home before Insert, each with groups of runnable commands', async () => {
    ran = []
    const tabs = menuTabs(session.commands(), documentAdapter)
    expect(tabs.map((tab) => tab.name).slice(0, 3)).toEqual(['Home', 'Insert', 'Layout'])
    const home = tabs[0]
    if (!home) throw new Error('no home tab')
    const entries = tabEntries(home, runner(false), false)
    const font = entries.find((entry) => entry.kind !== 'separator' && entry.kind !== 'heading' && entry.kind !== 'node' && entry.label === 'Font')
    if (!font || font.kind === 'separator' || font.kind === 'heading' || font.kind === 'node') throw new Error('no Font group')
    const bold = font.submenu?.find((entry) => entry.kind !== 'separator' && entry.kind !== 'heading' && entry.kind !== 'node' && entry.id === 'format.bold')
    expect(bold).toBeDefined()
    if (bold && bold.kind !== 'separator' && bold.kind !== 'heading' && bold.kind !== 'node') {
      expect(bold.shortcut).toBe('Ctrl+B')
      bold.onSelect?.()
    }
    expect(ran).toEqual(['format.bold'])
  })

  test('read only blocks every command that changes the document and keeps the others', async () => {
    const commands = session.commands()
    const bold = commands.find((c) => c.id === 'format.bold')
    const copy = commands.find((c) => c.id === 'select.all')
    if (!bold || !copy) throw new Error('missing commands')
    expect(entryFor(bold, runner(true), false)).toMatchObject({ disabled: true })
    expect(entryFor(copy, runner(true), false)).toMatchObject({ disabled: false })
  })

  test('the palette ranks exact labels first, shows shortcuts, groups by tab and opens panels for find', async () => {
    ran = []
    const groups = paletteGroups(session.commands(), 'bold', runner(false), false)
    expect(groups[0]?.items[0]?.label).toBe('Bold')
    expect(groups[0]?.items[0]?.hint).toBe('Ctrl+B')
    const find = paletteGroups(session.commands(), 'find and replace', runner(false), false).flatMap((group) => group.items).find((item) => item.id === 'edit.findReplace')
    find?.onSelect()
    expect(ran).toEqual(['panel:replace'])
    expect(paletteGroups(session.commands(), 'zzzzqq', runner(false), false)).toEqual([])
  })

  test('the checked state of the toolbar comes from the engine state at the selection', async () => {
    const store = new FormatStore(session, documentAdapter.queries, (run) => {
      run()
      return () => undefined
    })
    const off = store.subscribe(() => undefined)
    await session.run('caret.docStart', {})
    await session.run('caret.end', { extend: true })
    await store.settled()
    const before = documentAdapter.checked(store.get(), 'format.bold')
    await session.run('format.bold', {})
    await store.settled()
    const after = documentAdapter.checked(store.get(), 'format.bold')
    expect(typeof before).toBe('boolean')
    expect(after).toBe(!before)
    expect(documentAdapter.checked(store.get(), 'para.alignLeft')).toBe(true)
    await session.run('para.alignCenter', {})
    await store.settled()
    expect(documentAdapter.checked(store.get(), 'para.alignCenter')).toBe(true)
    expect(documentAdapter.checked(store.get(), 'para.alignLeft')).toBe(false)
    off()
  })
})
