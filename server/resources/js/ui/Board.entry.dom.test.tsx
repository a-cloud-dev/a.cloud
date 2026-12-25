import { act } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import { Board } from './Board'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const columns = [{ id: 'a', title: 'Open', add: 'Add to Open' }, { id: 'b', title: 'Done' }]

let root: Root
let host: HTMLElement
const added = vi.fn<(column: string, title: string) => void>()

beforeEach(async () => {
  added.mockClear()
  host = document.createElement('div')
  document.body.append(host)
  root = createRoot(host)
  await act(async () => root.render(<Board label="Work" help="Help" announce={() => ''} columns={columns} cards={[]} onAdd={() => undefined} onQuickAdd={added} />))
})

afterEach(async () => {
  await act(async () => root.unmount())
  document.body.replaceChildren()
})

const lines = () => [...host.querySelectorAll('input')]

async function enter(text: string) {
  const [line] = lines()
  if (!line) throw new Error('no line')
  const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set
  await act(async () => {
    set?.call(line, text)
    line.dispatchEvent(new Event('input', { bubbles: true }))
  })
  await act(async () => {
    line.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }))
  })
  return line
}

test('a column that takes entries has one line, in place of its button', () => {
  expect(lines().map((line) => line.getAttribute('aria-label'))).toEqual(['Add to Open'])
  expect(host.querySelector('button[aria-label="Add to Open"]')).toBeNull()
})

test('Enter adds the trimmed title and empties the line', async () => {
  const line = await enter('  Login  ')
  expect(added.mock.calls).toEqual([['a', 'Login']])
  expect(line.value).toBe('')
})

test('an empty line adds nothing', async () => {
  await enter('   ')
  expect(added).not.toHaveBeenCalled()
})
