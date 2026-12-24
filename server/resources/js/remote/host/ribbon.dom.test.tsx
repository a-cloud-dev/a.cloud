import { act } from 'react'
import { afterEach, beforeAll, expect, test, vi } from 'vitest'
import type { Json, WireNode } from '@a-cloud/ui/protocol'
import { later } from '@/ui/timers'
import { cleanup, click, draw, typeIn } from './testing.dom.tsx'

let width = 1440

beforeAll(() => {
  vi.stubGlobal('matchMedia', (query: string) => ({ matches: width <= Number(/max-width: (\d+)px/.exec(query)?.[1] ?? 0), media: query, addEventListener: () => undefined, removeEventListener: () => undefined }))
})

afterEach(() => {
  cleanup()
  width = 1440
  document.body.replaceChildren()
})

const tabs: Json = [
  {
    id: 'home',
    label: 'Home',
    groups: [
      {
        id: 'font',
        label: 'Font',
        icon: 'bold',
        shrink: 1,
        controls: [
          { kind: 'toggle', id: 'bold', label: 'Bold', icon: 'bold' },
          { kind: 'button', id: 'undo', label: 'Undo', icon: 'open' },
          { kind: 'gallery', id: 'style', label: 'Styles', items: [{ id: 'plain', label: 'Plain', sample: 'Aa' }, { id: 'loud', label: 'Loud', sample: 'AA' }] },
          { kind: 'select', id: 'size', label: 'Size', options: [{ value: '11', label: '11' }], free: 'number' },
        ],
      },
    ],
  },
  { id: 'pictures', label: 'Picture', context: { name: 'Picture tools', colour: 'violet' }, groups: [] },
]

const ribbon = (state: Record<string, Json>, events = ['command', 'file', 'tab']): WireNode[] => [
  [2, 'Ribbon', { label: 'Formatting', tabs, file: 'File' }, events, [3]],
  [3, 'RibbonState', state, [], []],
]

const button = (name: string) => [...document.querySelectorAll('button')].find((found) => (found.getAttribute('aria-label') ?? found.textContent) === name)
const tab = (name: string) => [...document.querySelectorAll('[role="tab"]')].find((found) => found.textContent === name)
const press = (key: string, init: KeyboardEventInit = {}, type = 'keydown') => act(async () => void (document.activeElement ?? document.body).dispatchEvent(new KeyboardEvent(type, { key, bubbles: true, ...init })))
const settle = () => act(() => new Promise<void>((resolve) => later(resolve, 60)))

test('a command is sent, and what is pressed follows the state sent apart', async () => {
  const drawn = await draw(ribbon({ values: { bold: { pressed: false } } }))
  await click(button('Bold'))

  expect(drawn.sent).toEqual([['command', { id: 'bold' }]])
  expect(button('Bold')?.getAttribute('aria-pressed')).toBe('false')
  await drawn.update([3, 'RibbonState', { values: { bold: { pressed: true }, undo: { disabled: true } } }, [], []])
  expect(button('Bold')?.getAttribute('aria-pressed')).toBe('true')
  expect(button('Undo')?.disabled).toBe(true)
})

test('a typed value is checked by the shell before it is sent', async () => {
  const drawn = await draw(ribbon({}))
  const field = document.querySelector<HTMLInputElement>('input[role="combobox"]')
  await typeIn(field, 'large')
  await press('Enter')
  expect(drawn.sent).toEqual([])

  await typeIn(field, '10,5')
  await press('Enter')
  expect(drawn.sent).toEqual([['command', { id: 'size', value: '10.5' }]])
})

const look = (name: string) => [...document.querySelectorAll('button')].find((found) => found.title === name)

test('a preview is told only to a page that listens', async () => {
  const drawn = await draw(ribbon({}))
  await act(async () => look('Plain')?.focus())
  await settle()

  expect(drawn.sent).toEqual([])
})

test('a preview goes once a frame with the last choice, and its end always arrives', async () => {
  const drawn = await draw(ribbon({}, ['command', 'preview']))
  await act(async () => {
    look('Plain')?.focus()
    look('Loud')?.focus()
  })
  await settle()
  expect(drawn.sent).toEqual([['preview', { id: 'style', value: 'loud' }]])

  await act(async () => look('Loud')?.blur())
  await settle()
  expect(drawn.sent.at(-1)).toEqual(['preview', { id: 'style', value: null }])
})

test('a tab for a chosen thing comes and goes, and the last ordinary tab returns', async () => {
  const drawn = await draw(ribbon({}))
  expect(tab('Picture')).toBeUndefined()

  await drawn.update([3, 'RibbonState', { shown: ['pictures'] }, [], []])
  await click(tab('Picture'))
  expect(tab('Picture')?.getAttribute('aria-selected')).toBe('true')
  expect(tab('Picture')?.getAttribute('aria-label')).toBe('Picture tools: Picture')
  await drawn.update([3, 'RibbonState', { shown: [] }, [], []])
  expect(tab('Home')?.getAttribute('aria-selected')).toBe('true')
  expect(drawn.sent).toEqual([['tab', 'pictures']])
})

test('Ctrl+F1 folds the ribbon and brings it back, and the first tab asks the page', async () => {
  const drawn = await draw(ribbon({}))
  await press('F1', { ctrlKey: true })
  expect(button('Bold')).toBeUndefined()
  await press('F1', { ctrlKey: true })
  expect(button('Bold')).toBeDefined()

  await click(button('File'))
  expect(drawn.sent).toEqual([['file', null]])
})

test('on a phone the same tabs come from a sheet', async () => {
  width = 375
  const drawn = await draw(ribbon({}))
  expect(tab('Home')).toBeUndefined()

  await click(button('Formatting'))
  await click(button('Bold'))
  expect(tab('Home')).toBeDefined()
  expect(drawn.sent).toEqual([['command', { id: 'bold' }]])
})
