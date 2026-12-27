import { act } from 'react'
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest'
import { checkbox, colour, date, number, section, select, text, time, type SurfaceFields } from '@a-cloud/ui/surface'
import { setLocale } from '@/i18n'
import { later } from '@/ui/timers'
import { control, draw, field, press, startPage, type } from '@/test-page'
import type { DialogAsked } from '../surface/protocol.ts'
import { fieldsTwice } from './askedTabs.ts'
import { SurfaceDialog } from './surfaceDialog.tsx'

beforeEach(async () => {
  startPage()
  await new Promise<void>((done) => void later(done, 1))
})
afterEach(() => act(async () => setLocale('en')))

const alerts = () => [...document.querySelectorAll('[role="alert"]')].map((one) => one.textContent)
const key = (label: string, name: string) => act(async () => field(label).dispatchEvent(new KeyboardEvent('keydown', { key: name, bubbles: true, cancelable: true })))
const leave = (label: string) => act(async () => field(label).blur())
const tab = (name: string) => [...document.querySelectorAll<HTMLElement>('[role="tab"]')].find((one) => one.textContent === name)
const openTab = (name: string) => act(async () => tab(name)?.dispatchEvent(new MouseEvent('mousedown', { bubbles: true })))
const shown = () => document.querySelector('[role="tab"][aria-selected="true"]')?.textContent

async function ask(more: object) {
  const answer = vi.fn<(value: unknown) => void>()
  const asked: DialogAsked = { t: 'dialog', id: 1, title: 'Paragraph', confirm: 'Apply', fields: {}, ...more }
  await draw(<SurfaceDialog asked={asked} app="Easel" answer={answer} />)
  return answer
}
const askFields = (fields: SurfaceFields, more = {}) => ask({ fields, ...more })

describe('the dialog of a surface', () => {
  test('answers all values and what was touched, in the order of the dialog', async () => {
    const answer = await askFields({ title: text('Title', { value: 'Tea' }), size: section('Size', { width: number('Width', { value: 12.34567 }), height: number('Height') }), allDay: checkbox('All day') })

    await type('Height', '3')
    await type('Title', 'Coffee')
    await press('Apply')

    expect(answer).toHaveBeenCalledExactlyOnceWith({ values: { title: 'Coffee', width: 12.34567, height: 3, allDay: false }, changed: ['title', 'height'] })
  })

  test('answers null when left', async () => {
    const answer = await askFields({ title: text('Title') })

    await type('Title', 'Coffee')
    await press('Cancel')

    expect(answer).toHaveBeenCalledExactlyOnceWith(null)
  })

  test('says of a mixed selection that it differs, and leaves it alone until it is touched', async () => {
    const answer = await askFields({
      font: text('Font', { value: null }),
      size: number('Size', { value: null, required: false }),
      bold: checkbox('Bold', { value: null }),
      day: date('Day', { value: null }),
      at: time('At', { value: null }),
      fill: colour('Fill', { value: null, none: 'No fill' }),
      way: select('Way', { up: 'Upright', across: 'Across' }, { value: null }),
    })

    expect(['Font', 'Size', 'Day', 'At', 'Fill'].map((label) => field(label).placeholder)).toEqual(Array(5).fill('Different values'))
    expect(document.querySelector<HTMLInputElement>('input[type="checkbox"]')?.indeterminate).toBe(true)
    expect(document.body.textContent).toContain('WayDifferent values')
    await leave('Day')
    await leave('At')
    await type('Size', '4')
    await type('Size', '')
    await press('Apply')

    expect(answer).toHaveBeenCalledExactlyOnceWith({ values: { font: null, size: null, bold: null, day: null, at: null, fill: null, way: null }, changed: ['size'] })
  })

  test('turns what is typed into the unit of the field, by the language', async () => {
    setLocale('de')
    const answer = await askFields({ width: number('Breite', { unit: 'mm', value: 10.5, least: 1, most: 100 }) })

    expect(field('Breite').value).toBe('10,5')
    await type('Breite', '2,5 cm')
    await leave('Breite')
    expect(field('Breite').value).toBe('25')
    await press('Apply')

    expect(answer).toHaveBeenCalledExactlyOnceWith({ values: { width: 25 }, changed: ['width'] })
  })

  test('holds a number to its least, its most and its steps', async () => {
    const answer = await askFields({ width: number('Width', { unit: 'mm', least: 1, most: 50 }), guests: number('Guests'), lines: number('Lines', { step: 0.5, value: 1 }) })

    await type('Width', '2 in')
    await type('Guests', '2.5')
    await press('Apply')
    expect(alerts()).toEqual(['At most 50 mm.', 'Only in steps of 1.'])
    await type('Width', 'wide')
    await type('Guests', '2')
    await press('Apply')
    expect(alerts()).toEqual(['Please enter a number.'])
    expect(answer).not.toHaveBeenCalled()

    await type('Width', '50')
    await key('Width', 'ArrowUp')
    await key('Lines', 'ArrowUp')
    await press('Apply')
    expect(answer).toHaveBeenCalledExactlyOnceWith({ values: { width: 50, guests: 2, lines: 1.5 }, changed: ['width', 'guests', 'lines'] })
  })

  test('offers suggestions and takes any other text', async () => {
    const answer = await askFields({ font: text('Font', { value: 'Inter', suggestions: ['Carlito', 'Caladea', 'Inter'] }) })
    const offered = () => [...document.querySelectorAll('[role="option"]')].map((one) => one.textContent)

    expect(offered()).toEqual([])
    await key('Font', 'ArrowDown')
    expect(offered()).toEqual(['Carlito', 'Caladea', 'Inter'])
    await type('Font', 'ca')
    expect(offered()).toEqual(['Carlito', 'Caladea'])
    await key('Font', 'ArrowDown')
    await key('Font', 'ArrowDown')
    await key('Font', 'Enter')
    expect([field('Font').value, offered()]).toEqual(['Caladea', []])
    await type('Font', 'Mine')
    await press('Apply')

    expect(answer).toHaveBeenCalledExactlyOnceWith({ values: { font: 'Mine' }, changed: ['font'] })
  })

  test('takes a colour by its name in hex, from the palette, or none', async () => {
    const answer = await askFields({ fill: colour('Fill', { value: '#1a73e8', none: 'No fill' }), line: colour('Line', { none: 'No line' }), ink: colour('Ink') })

    await type('Fill', 'blue')
    await press('Apply')
    expect(alerts()).toEqual(['Please check the format.'])
    await type('Fill', '1A73E9')
    expect(field('Line').placeholder).toBe('No line')
    await press('Choose colour: Line')
    await press('#ff0000')
    expect(field('Line').value).toBe('#ff0000')
    await press('Choose colour: Line')
    await press('No line')
    await press('Choose colour: Ink')
    expect(() => control('None')).toThrow()
    await press('Apply')

    expect(answer).toHaveBeenCalledExactlyOnceWith({ values: { fill: '#1a73e9', line: '', ink: '' }, changed: ['fill', 'line'] })
  })

  const tabs = [
    { title: 'Paper', fields: { width: number('Width', { required: true, value: 210 }) } },
    { title: 'Margins', fields: { edge: section('Edges', { top: number('Top', { required: true }), left: number('Left') }) } },
  ]

  test('brings a wrong field on a hidden tab to the front', async () => {
    const answer = await ask({ fields: undefined, tabs })

    expect([shown(), document.activeElement]).toEqual(['Paper', field('Width')])
    await press('Apply')
    expect([shown(), alerts(), document.activeElement]).toEqual(['Margins', ['Please fill in this field.'], field('Top')])
    await type('Top', '20')
    await openTab('Paper')
    await type('Width', '297')
    await press('Apply')

    expect(answer).toHaveBeenCalledExactlyOnceWith({ values: { width: 297, top: 20, left: null }, changed: ['width', 'top'] })
  })

  test('opens at the field the surface found wrong', async () => {
    await ask({ fields: undefined, tabs, errors: { left: 'Too far left' } })

    expect([shown(), alerts(), document.activeElement]).toEqual(['Margins', ['Too far left'], field('Left')])
  })

  test('the same key twice is found, also across tabs and sections', () => {
    const base = { t: 'dialog', id: 1, title: 'x', confirm: 'x' } as const
    const plain = { kind: 'text', label: 'x' } as const
    expect(fieldsTwice({ ...base, tabs: [{ title: 'a', fields: { top: plain } }, { title: 'b', fields: { more: { kind: 'section', title: 'x', fields: { top: plain, low: plain } } } }] })).toEqual(['top'])
    expect(fieldsTwice({ ...base, fields: { top: { kind: 'section', title: 'x', fields: { top: plain } }, low: plain } })).toEqual([])
  })
})
