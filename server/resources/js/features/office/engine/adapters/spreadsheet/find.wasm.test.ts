import { describe, expect, test } from 'vitest'
import { findScope, replaceInScope } from './find'
import { windowOf } from '../realKind'
import { openSheet, sheetWasmBuilt } from './realSheet'

describe.skipIf(!sheetWasmBuilt)('spreadsheet find and replace', () => {
  test('matches whole cells with case sensitivity, saves XLSX, and undoes the bulk change', async () => {
    const session = await openSheet('sample.csv', 'Team,Notes\nAlpha,alpha\nAlphabet,Alpha\n')
    const options = { what: 'Alpha', wholeCell: true, matchCase: true, within: 'sheet', all: true } as const
    expect(await session.query('edit.find', options)).toMatchObject({
      count: 2, results: [{ cell: 'A2' }, { cell: 'B3' }],
    })
    expect(await session.run('edit.replace', { ...options, with: 'Omega' })).toBe(true)
    expect(session.outcome()?.result).toEqual({ replaced: 2 })
    const reopened = await openSheet('sample.xlsx', await session.save('xlsx'))
    type View = { cells: { r: number; c: number; t: string }[] }
    const cells = (view: View) => view.cells.filter(({ r }) => r > 0).map(({ t }) => t)
    expect(cells(await windowOf<View>(reopened, {}))).toEqual(['Omega', 'alpha', 'Alphabet', 'Omega'])
    expect(await session.undo()).toBe(true)
    expect(cells(await windowOf<View>(session, {}))).toEqual(['Alpha', 'alpha', 'Alphabet', 'Alpha'])
  })

  test('a sheet switch cannot replace identical hits at the same cell address', async () => {
    const session = await openSheet('sample.csv', 'Alpha')
    await session.run('home.insertSheet', { name: 'Other' })
    await session.run('cell.set', { cell: 'A1', input: 'Alpha' })
    await session.run('sheet.activate', { sheet: 0 })
    const scope = findScope(session)
    const options = { what: 'Alpha', wholeCell: true, matchCase: true, within: 'sheet', all: true } as const
    expect(scope?.sheet).toBe(0)
    expect(await session.query('edit.find', options)).toMatchObject({ count: 1 })
    await session.run('sheet.activate', { sheet: 1 })
    expect(await session.query('edit.find', options)).toMatchObject({ count: 1 })
    expect(await replaceInScope(session, scope, options, 'Omega')).toBeNull()
    expect(await session.query('edit.find', options)).toMatchObject({ count: 1 })
    expect(await replaceInScope(session, findScope(session), options, 'Omega')).toBe(1)
    await session.run('sheet.activate', { sheet: 0 })
    expect(await session.query('edit.find', options)).toMatchObject({ count: 1 })
  })

  test('Replace All works without scanning, but rejects a worksheet switch already queued', async () => {
    const session = await openSheet('sample.csv', 'Alpha')
    await session.run('home.insertSheet', { name: 'Other' })
    await session.run('cell.set', { cell: 'A1', input: 'Alpha' })
    await session.run('sheet.activate', { sheet: 0 })
    const submitted = findScope(session)
    const options = { what: 'Alpha', wholeCell: true, matchCase: true, within: 'sheet', all: true } as const
    const switchPending = session.run('sheet.activate', { sheet: 1 })
    expect(await replaceInScope(session, submitted, options, 'Omega')).toBeNull()
    await switchPending
    expect(await replaceInScope(session, findScope(session), options, 'Omega')).toBe(1)
    expect(await windowOf<{ formula: string }>(session, {})).toMatchObject({ formula: 'Omega' })
    await session.run('sheet.activate', { sheet: 0 })
    expect(await windowOf<{ formula: string }>(session, {})).toMatchObject({ formula: 'Alpha' })
  })

  test('Replace All with no matching cells leaves undo history and dirty state alone', async () => {
    const session = await openSheet('sample.csv', 'Alpha')
    const options = { what: 'Omega', wholeCell: true, matchCase: true, within: 'sheet', all: true } as const
    expect(await replaceInScope(session, findScope(session), options, 'Other')).toBe(0)
    expect(session.state()).toMatchObject({ dirty: false, canUndo: false })
  })

})
