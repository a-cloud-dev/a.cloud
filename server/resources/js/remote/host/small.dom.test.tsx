import { afterEach, beforeAll, expect, test, vi } from 'vitest'
import { prepareLateParts } from './lateParts.ts'
import { cleanup, click, draw } from './testing.dom.tsx'

afterEach(cleanup)
beforeAll(prepareLateParts)

for (const name of ['offsetWidth', 'offsetHeight', 'clientWidth', 'clientHeight']) Object.defineProperty(HTMLElement.prototype, name, { configurable: true, get: () => 800 })

const box = (container: HTMLElement) => container.querySelector('[role="checkbox"], input[type="checkbox"]')
const ticked = (container: HTMLElement) => {
  const found = box(container)
  if (!(found instanceof HTMLInputElement)) return found?.getAttribute('aria-checked')
  return found.indeterminate ? 'mixed' : String(found.checked)
}

test.each([
  ['ListItem', { title: 'Weekly', checked: 'some' }, 'check'],
  ['Checkbox', { label: 'Weekly', checked: 'some' }, 'change'],
])('a tick for a part of the chosen is said as mixed, and a press makes it true, the next one false: %s', async (type, props, event) => {
  const { container, sent } = await draw([[2, type, props, [event], []]])

  expect(ticked(container)).toBe('mixed')
  await click(box(container))
  expect(ticked(container)).toBe('true')
  await click(box(container))

  expect(sent).toEqual([[event, true], [event, false]])
})

test.each([true, false])('a row that opens something below says whether it is open: %s', async (expanded) => {
  const { container } = await draw([[2, 'ListItem', { title: 'Older letters', expanded }, ['press'], []]])

  expect(container.querySelector('[data-row-stop]')?.getAttribute('aria-expanded')).toBe(String(expanded))
})

test('a row without a word on it says nothing', async () => {
  const { container } = await draw([[2, 'ListItem', { title: 'Letter' }, ['press'], []]])

  expect(container.querySelector('[data-row-stop]')?.hasAttribute('aria-expanded')).toBe(false)
})

test('a mark of a card stands at the end of its line', async () => {
  const card = { id: 'c', column: 'a', title: 'Paint', marks: [{ kind: 'avatar', name: 'Pia Nord', end: true }, { kind: 'tag', label: 'quay' }] }
  const { container } = await draw([[2, 'Board', { label: 'Work', columns: [{ id: 'a', title: 'A' }], cards: [card] }, [], []]])
  const [front, end] = container.querySelectorAll('[data-slot="card-marks"] > span')

  expect(front?.textContent).toBe('quay')
  expect(end?.querySelector('[aria-label="Pia Nord"]')).not.toBeNull()
})

test('a row can wrap its title and marks and a select can fit its text', async () => {
  const { container } = await draw([
    [2, 'Row', {}, [], [3, 4]],
    [3, 'ListItem', { title: 'Meeting', wrap: true, trailing: [{ kind: 'chip', label: 'Today' }] }, [], []],
    [4, 'Select', { label: 'Day', value: 'a', fit: true, options: [{ label: 'Today', value: 'a' }] }, ['change'], []],
  ])
  expect(container.querySelector('[data-slot="item-title"]')?.classList.contains('line-clamp-2')).toBe(true)
  expect(container.querySelector('[data-ends] [data-slot="row"]')?.classList.contains('flex-wrap')).toBe(true)
  expect(container.querySelector('[data-slot="field"]')?.hasAttribute('data-fit')).toBe(true)
})

test('turning a list page reveals the start of the new list', async () => {
  const list = (from: number): import('@a-cloud/ui/protocol').WireNode => [2, 'List', { page: { from, to: from, total: 3 } }, ['page'], [3]]
  const { container, update } = await draw([list(1), [3, 'ListItem', { title: 'Entry' }, [], []]])
  const start = container.querySelector('[data-slot="paging"]')?.parentElement
  if (!start) throw new Error('no list')
  start.scrollIntoView = vi.fn()
  await update(list(2))
  expect(start.scrollIntoView).toHaveBeenCalledOnce()
})
