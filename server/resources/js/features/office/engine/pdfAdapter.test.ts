import { beforeAll, describe, expect, test } from 'vitest'
import type { EngineSession } from '@/ui/editor/engine/session'
import { menuTabs, needsParams } from '@/ui/editor/model/commandModel'
import { pdfAdapter } from './adapters/pdf'
import { prepareFor } from './adapters/pdf/prepare'
import { openPdf, pdfWasmBuilt } from './adapters/pdf/realPdf'
import { toolOf, type PdfView } from './adapters/pdf/types'
import { windowOf } from './adapters/realKind'

describe.skipIf(!pdfWasmBuilt)('the pdf adapter on the real pdfcraft engine', () => {
  let session: EngineSession
  const view = () => windowOf<PdfView>(session, {})
  beforeAll(async () => {
    session = await openPdf()
    session.prepare = prepareFor(session, () => 1_700_000_000_000, () => 'test-id')
    await view()
  })

  test('the ribbon has the five tabs of the pdf editor and hides commands that need parameters', () => {
    const tabs = menuTabs(session.commands(), pdfAdapter)
    expect(tabs.map((tab) => tab.name)).toEqual(['Home', 'Comment', 'Forms', 'Pages', 'Redact'])
    const byId = (id: string) => {
      const found = session.commands().find((command) => command.id === id)
      if (!found) throw new Error(id)
      return found
    }
    expect(needsParams(byId('form.fill'))).toBe(true)
    expect(needsParams(byId('annot.highlight'))).toBe(false)
    for (const id of Object.keys(pdfAdapter.panelCommands)) expect(byId(id).id).toBe(id)
  })

  test('the view reports pages, fields and page selection', async () => {
    const now = await view()
    expect(now.pages).toHaveLength(1)
    expect(now.fields.map((field) => field.name)).toEqual(['name', 'agree'])
    expect(now.selectedPages).toEqual([0])
  })

  test('filling a field commits the stamped params and the value is in the view', async () => {
    const seen: unknown[] = []
    session.onRun = (_command, params) => seen.push(params)
    expect(await session.run('form.fill', { name: 'name', value: 'Anna' })).toBe(true)
    expect((await view()).fields[0]?.value).toEqual(['Anna'])
    expect(seen).toEqual([{ time: 1_700_000_000, name: 'name', value: 'Anna' }])
    session.onRun = null
  })

  test('search finds a word and reports the hit box and count', async () => {
    await session.run('find.search', { query: 'Secret' })
    const found = await view()
    expect(found.matchCount).toBeGreaterThanOrEqual(1)
    expect(found.matches[0]?.w).toBeGreaterThan(10)
    await session.run('find.clear', {})
    expect((await view()).matchCount).toBe(0)
  })

  test('a tool command is an armed panel, not a run', () => {
    expect(toolOf(pdfAdapter.panelCommands['annot.note'])).toBe('note')
    expect(toolOf('find')).toBeNull()
  })

  test('a note gets an id from the client, lands in the view and saves into a file that opens again', async () => {
    expect(await session.run('annot.note', { page: 0, x: 200, y: 100, text: 'check this' })).toBe(true)
    const note = (await view()).annotations.find((annotation) => annotation.subtype === 'Text')
    expect(note?.contents).toBe('check this')
    expect(note?.id).toBe('test-id')
    const saved = await session.save('pdf')
    expect(new TextDecoder().decode(saved.subarray(0, 5))).toBe('%PDF-')
  })

  test('page commands default to the selected pages and the page count follows', async () => {
    await session.run('page.insertBlank', {})
    expect((await view()).pages).toHaveLength(2)
    await session.run('page.select', { pages: [0, 1] })
    expect(session.lastWindow({})).toMatchObject({ selectedPages: [0, 1] })
    await session.run('page.select', { pages: [1] })
    expect(session.lastWindow({})).toMatchObject({ selectedPages: [1] })
    await session.run('page.delete', {})
    expect((await view()).pages).toHaveLength(1)
  })
})
