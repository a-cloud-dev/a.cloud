import { act } from 'react'
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest'
import { checkbox, colour, date, fact, number, password, section, select, text, time, when, type SurfaceFields } from '@a-cloud/ui/surface'
import { setLocale } from '@/i18n'
import { later } from '@/ui/timers'
import { control, draw, field, press, startPage, type } from '@/test-page'
import type { DialogAsked } from '../surface/protocol.ts'
import { fieldsTwice } from './askedTabs.ts'
import { fieldsAstray, shownKeys } from './askedWhen.ts'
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
  const asked: DialogAsked = { t: 'dialog', id: 1, clicked: true, title: 'Paragraph', confirm: 'Apply', fields: {}, ...more }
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

  const split = {
    how: select('Split', { count: 'By pages', size: 'By size' }),
    pages: when({ field: 'how', is: 'count' }, number('Pages', { required: true })),
    limit: when({ field: 'how', is: ['size'] }, section('Limit', { most: number('Largest', { required: true, value: 5 }), strict: checkbox('Strict'), margin: when({ field: 'strict', is: true }, number('Margin')) })),
  }
  const choose = async (from: string, to: string) => {
    await act(async () => void control(from).dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, button: 0 })))
    await act(async () => [...document.querySelectorAll<HTMLElement>('[role^="menuitem"]')].find((one) => one.textContent === to)?.click())
  }
  const labels = () => [...document.querySelectorAll('label')].map((one) => one.textContent)

  test('shows a field only for the choice it belongs to, and asks and answers no other', async () => {
    const answer = await askFields(split)
    expect(labels()).toContain('Pages')
    expect(labels()).not.toContain('Largest')
    await choose('By pages', 'By size')
    expect(labels()).not.toContain('Pages')
    expect(labels()).not.toContain('Margin')
    await press('Apply')
    expect(answer).toHaveBeenCalledExactlyOnceWith({ values: { how: 'size', most: 5, strict: false }, changed: ['how'] })
  })

  test('keeps what was typed while a field is hidden, and hides what depends on a hidden one', async () => {
    const answer = await askFields(split)
    await type('Pages', '3')
    await choose('By pages', 'By size')
    await act(async () => document.querySelector<HTMLInputElement>('input[type="checkbox"]')?.click())
    expect(labels()).toContain('Margin')
    await choose('By size', 'By pages')
    expect(labels()).not.toContain('Margin')
    expect(field('Pages').value).toBe('3')
    await press('Apply')
    expect(answer).toHaveBeenCalledExactlyOnceWith({ values: { how: 'count', pages: 3 }, changed: ['how', 'pages'] })
  })

  test('starts at the first field that is there', async () => {
    await askFields({ pages: when({ field: 'how', is: 'size' }, number('Pages')), note: text('Note'), how: split.how })
    expect(document.activeElement).toBe(field('Note'))
  })

  test('a field that depends on none of the dialog, or on itself, is named', () => {
    const base = { t: 'dialog', id: 1, clicked: true, title: 'x', confirm: 'x' } as const
    const plain = { kind: 'text', label: 'x' } as const
    const on = (name: string) => ({ ...plain, when: { field: name, is: 'x' } })
    expect(fieldsAstray({ ...base, fields: { a: on('gone'), b: on('c'), c: on('b'), d: plain, e: on('d') } })).toEqual(['a', 'b', 'c'])
  })

  test('a long chain of fields that each depend on the one before, twice, is walked once', () => {
    const on = (step: number) => ({ field: `f${step - 1}`, is: true })
    const steps = Array.from({ length: 60 }, (_, index) => index + 1)
    const tabs = [
      { title: 'a', fields: { f0: { kind: 'checkbox' as const, label: 'x' } } },
      { title: 'b', fields: Object.fromEntries(steps.map((step) => [`s${step}`, { kind: 'section' as const, title: 'x', when: on(step), fields: { [`f${step}`]: { kind: 'checkbox' as const, label: 'x', when: on(step) } } }])) },
    ]
    const asked = { t: 'dialog', id: 1, clicked: true, title: 'x', confirm: 'x', tabs } as const
    const looked = vi.fn((key: string) => key !== 'f59')

    expect(fieldsAstray(asked)).toEqual([])
    expect(shownKeys(asked, looked).size).toBe(60)
    expect(looked.mock.calls.length).toBeLessThanOrEqual(120)
  })

  test('a password is answered, not named as changed, and not filled in by the browser', async () => {
    const answer = await askFields({ name: text('Name'), key: password('Password', { required: true, example: 'As you got it' }) })

    expect([field('Password').type, field('Password').autocomplete, field('Password').placeholder]).toEqual(['password', 'new-password', 'As you got it'])
    await press('Apply')
    expect(answer).not.toHaveBeenCalled()
    await type('Name', 'Pier')
    await type('Password', 'rope and tide')
    await press('Apply')
    expect(answer).toHaveBeenCalledExactlyOnceWith({ values: { name: 'Pier', key: 'rope and tide' }, changed: ['name'] })
  })

  test('lines to read stand between the fields and are not answered', async () => {
    const answer = await askFields({ pages: fact('Pages', '12'), size: fact('Size', '3 MB'), secret: when({ field: 'more', is: true }, fact('Made by', 'Harbour')), title: text('Title', { value: 'Tea' }), more: checkbox('More') })

    expect([...document.querySelectorAll('dl')].map((list) => list.textContent)).toEqual(['Pages12Size3 MB'])
    expect(document.activeElement).toBe(field('Title'))
    await act(async () => document.querySelector<HTMLInputElement>('input[type="checkbox"]')?.click())
    expect(document.querySelector('dl')?.textContent).toBe('Pages12Size3 MBMade byHarbour')
    await press('Apply')
    expect(answer).toHaveBeenCalledExactlyOnceWith({ values: { title: 'Tea', more: true }, changed: ['more'] })
  })

  test.each([
    ['without a field', {}, 'Apply'],
    ['with only lines to read', { fields: { pages: fact('Pages', '12') } }, 'Apply'],
    ['that cannot be undone', { danger: true }, 'Cancel'],
  ])('a question %s takes the keyboard, so that nothing is typed into what is behind it', async (_, more, label) => {
    await ask(more)
    expect(document.activeElement).toBe(control(label))
  })

  test('says what is wrong with all of it above the fields', async () => {
    await askFields({ title: text('Title') }, { error: 'The file could not be opened' })
    expect(alerts()).toEqual(['The file could not be opened'])
  })

  test('takes a number between two steps when it may, and the arrows still go by steps', async () => {
    const answer = await askFields({ scale: number('Scale', { between: true, least: 1, most: 9, example: '1.5' }) })

    expect(field('Scale').placeholder).toBe('1.5')
    await type('Scale', '1.5')
    await key('Scale', 'ArrowUp')
    expect(field('Scale').value).toBe('2.5')
    await type('Scale', '1.25')
    await press('Apply')
    expect(answer).toHaveBeenCalledExactlyOnceWith({ values: { scale: 1.25 }, changed: ['scale'] })
  })

  test('nothing depends on a line to read, and its key is taken', () => {
    const pages = { kind: 'fact' as const, label: 'Pages', value: '12' }
    const asked = (fields: NonNullable<DialogAsked['fields']>): DialogAsked => ({ t: 'dialog', id: 1, clicked: true, title: '', confirm: '', fields })
    expect(fieldsAstray(asked({ pages, title: { kind: 'text', label: 'Title', when: { field: 'pages', is: '12' } } }))).toEqual(['title'])
    expect(fieldsTwice(asked({ pages, more: { kind: 'section', title: 'More', fields: { pages: { kind: 'number', label: 'Pages' } } } }))).toEqual(['pages'])
  })

  test('the same key twice is found, also across tabs and sections', () => {
    const base = { t: 'dialog', id: 1, clicked: true, title: 'x', confirm: 'x' } as const
    const plain = { kind: 'text', label: 'x' } as const
    expect(fieldsTwice({ ...base, tabs: [{ title: 'a', fields: { top: plain } }, { title: 'b', fields: { more: { kind: 'section', title: 'x', fields: { top: plain, low: plain } } } }] })).toEqual(['top'])
    expect(fieldsTwice({ ...base, fields: { top: { kind: 'section', title: 'x', fields: { top: plain } }, low: plain } })).toEqual([])
  })
})
