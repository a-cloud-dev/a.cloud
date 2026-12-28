import { afterEach, beforeAll, expect, test } from 'vitest'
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
