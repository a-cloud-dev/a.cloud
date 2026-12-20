import { describe, expect, test } from 'vitest'
import { readFileSync } from 'node:fs'
import { editableTabStops, widgetsInReadingOrder } from './adapters/pdf/formWidgets'
import { prepareFor } from './adapters/pdf/prepare'
import type { PdfView } from './adapters/pdf/types'
import { kindBuilt, openKind, windowOf } from './adapters/realKind'

const FIXTURE = 'tests/fixtures/pdf/forms-navigation.pdf'

describe.skipIf(!kindBuilt('pdf'))('form navigation fixture with the real PdfCraft engine', () => {
  test('uses the engine geometry and preserves multiline text and exported choice values across save/reopen', async () => {
    const session = await openKind('pdf', 'forms-navigation.pdf', readFileSync(FIXTURE))
    session.prepare = prepareFor(session, () => 1_700_000_000_000, () => 'forms-fixture')
    const original = await windowOf<PdfView>(session, {})
    expect(original.pages).toHaveLength(6)
    expect(original.fields.find((field) => field.name === 'locked')).toMatchObject({ readOnly: true, kind: 'combo', value: ['Approved'] })
    expect(original.fields.find((field) => field.name === 'notes')?.multiline).toBe(true)
    const stops = editableTabStops(widgetsInReadingOrder(original.fields), false)
    expect(stops.map(({ field, widget }) => [field.name, widget.page])).toEqual([['name', 0], ['notes', 0], ['last', 5], ['status', 5]])
    expect(await session.run('form.fill', { name: 'notes', value: 'One line\nA second line' })).toBe(true)
    expect(await session.run('form.fill', { name: 'status', value: ['ready'] })).toBe(true)
    const saved = await session.save('pdf')
    const reopened = await openKind('pdf', 'forms-navigation.pdf', saved)
    const view = await windowOf<PdfView>(reopened, {})
    expect(view.fields.find((field) => field.name === 'notes')?.value).toEqual(['One line\nA second line'])
    expect(view.fields.find((field) => field.name === 'status')?.value).toEqual(['ready'])
    expect(view.fields.find((field) => field.name === 'locked')?.value).toEqual(['Approved'])
  })
})
