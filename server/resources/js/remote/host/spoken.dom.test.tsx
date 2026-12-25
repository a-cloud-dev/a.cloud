import { afterEach, beforeAll, describe, expect, test } from 'vitest'
import type { WireNode } from '@a-cloud/ui/protocol'
import { cleanup, draw } from './testing.dom.tsx'

afterEach(cleanup)

beforeAll(() => {
  for (const name of ['offsetWidth', 'offsetHeight', 'clientWidth', 'clientHeight']) Object.defineProperty(HTMLElement.prototype, name, { configurable: true, get: () => 800 })
})

const boxes = () => [...document.querySelectorAll('[role="checkbox"], input[type="checkbox"]')].map((box) => box.getAttribute('aria-label') ?? box.closest('label')?.textContent)
const images = () => [...document.querySelectorAll('[role="img"]')].map((image) => image.getAttribute('aria-label'))
const table = (cells: unknown[]): WireNode => [2, 'Table', { label: 'People', selectable: true, columns: [{ key: 'name', title: 'Name' }], rows: [{ id: 'a', cells: [cells] }] }, ['select'], []]
const item = (props: Record<string, unknown>): WireNode[] => [
  [2, 'List', { label: 'Changes' }, [], [3]],
  [3, 'ListItem', props, [], []],
]

describe('what a screen reader says of a line', () => {
  test('a picture beside the name of the person is not said a second time', async () => {
    await draw([table([{ kind: 'avatar', name: 'Pia Holm' }, { kind: 'text', text: 'Pia Holm' }])])

    expect(images()).toEqual([])
    expect(boxes()).toContain('Select Pia Holm')
  })

  test('a picture that stands alone, or for somebody else, is said', async () => {
    await draw([table([{ kind: 'avatar', name: 'Pia Holm' }, { kind: 'text', text: 'Tides' }])])

    expect(images()).toEqual(['Pia Holm'])
    expect(boxes()).toContain('Select Pia Holm Tides')
  })

  test('a sign before a title is said only when the title does not say it', async () => {
    await draw(item({ title: 'Changed Tides', leading: [{ kind: 'icon', icon: 'edit', label: 'Changed' }, { kind: 'avatar', name: 'Pia Holm' }] }))
    expect(images()).toEqual(['Pia Holm'])
    cleanup()

    await draw(item({ title: 'Tides', leading: [{ kind: 'icon', icon: 'edit', label: 'Changed' }] }))
    expect(images()).toEqual(['Changed'])
  })
})
