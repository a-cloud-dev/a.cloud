import { afterEach, expect, test, vi } from 'vitest'
import type { WireNode } from '@a-cloud/ui/protocol'
import { cleanup, draw } from './testing.dom.tsx'

vi.mock('@inertiajs/react', async (original) => ({ ...(await original<typeof import('@inertiajs/react')>()), Head: () => null }))

afterEach(cleanup)

const header: WireNode = [2, 'AppHeader', { title: 'June' }, [], []]
const surface: WireNode = [3, 'Surface', { name: 'grid', label: 'Grid', height: 'fill' }, [], []]
const calendar: WireNode = [3, 'Calendar', { label: 'June', view: 'week', date: '2027-06-14', entries: [] }, [], []]
const words: WireNode = [3, 'Text', {}, [], ['Nothing planned']]
const notice: WireNode = [5, 'Callout', { title: 'Your calendar is still empty.' }, [], []]
const low: WireNode = [3, 'Surface', { name: 'grid', label: 'Grid' }, [], []]
const toast: WireNode = [4, 'Toast', { message: 'Saved' }, [], []]

const hasRoom = () => document.querySelector('[data-slot="page-body"]')?.className.includes('data-round-action')

test.each([
  ['a surface below a header', [header, surface], false],
  ['a calendar below a header', [header, calendar], false],
  ['a calendar alone', [calendar], false],
  ['a calendar and a passing message', [header, calendar, toast], false],
  ['a calendar with a notice above it', [header, notice, calendar], false],
  ['a low surface below words', [header, notice, low], true],
  ['words', [header, words], true],
])('room for the round button in a filled page: %s', async (_, nodes: WireNode[], expected) => {
  await draw(nodes, {}, { fill: true }, nodes.map(([id]) => id))
  expect(hasRoom()).toBe(expected)
})
