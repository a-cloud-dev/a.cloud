import { act } from 'react'
import { afterEach, expect, test, vi } from 'vitest'
import { cleanup, draw } from './testing.dom.tsx'

vi.mock('@/ui/hooks/useMediaQuery', async (original) => ({ ...(await original<object>()), useIsPhone: () => false }))

afterEach(cleanup)

const press = (element: Element | null | undefined, key: string, more: object = {}) => act(async () => void element?.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true, ...more })))

async function menuOf(container: HTMLElement) {
  const buttons = [...container.querySelectorAll('button[aria-haspopup="menu"]')]
  await act(async () => void buttons.at(-1)?.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, button: 0 })))
  return [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')]
}

const list = (props: object, events: string[]) => draw([[2, 'List', { label: 'Tasks' }, [], [3]], [3, 'ListItem', { id: '1', title: 'Order the rope', ...props }, events, []]])

test('Shift and the arrows move a row in and out by one step only', async () => {
  const { container, sent } = await list({}, ['indent'])
  const row = container.querySelector('li')
  expect(row?.tabIndex).toBe(0)
  await press(row, 'ArrowRight', { shiftKey: true, altKey: true })
  await press(row, 'ArrowLeft', { shiftKey: true })
  expect(sent).toEqual([])
  await press(row, 'ArrowRight', { shiftKey: true })
  await press(row, 'ArrowRight', { shiftKey: true })
  expect(sent).toEqual([['indent', true]])
  expect(row?.getAttribute('aria-level')).toBe('2')
})

test('an empty title is not sent, a new one once', async () => {
  const { container, sent } = await list({}, ['rename'])
  const type = async (text: string, key: string) => {
    await act(async () => container.querySelector<HTMLElement>('[data-row-stop]')?.click())
    const field = container.querySelector('input')
    if (field) field.value = text
    await press(field, key)
  }
  await type('  ', 'Enter')
  await type('Order chain', 'Escape')
  expect(sent).toEqual([])
  await type('Order chain ', 'Enter')
  expect(sent).toEqual([['rename', 'Order chain']])
  expect(container.querySelector('[data-slot=item-title]')?.textContent).toBe('Order chain')
})

test('a row that is opened keeps its press and is renamed from its menu', async () => {
  const { container, sent } = await list({}, ['press', 'rename', 'remove'])
  await act(async () => container.querySelector<HTMLElement>('[data-row-stop]')?.click())
  expect(sent).toEqual([['press', null]])
  const entries = await menuOf(container)
  expect(entries.map((entry) => entry.textContent)).toEqual(['RenameF2', 'Remove'])
  await act(async () => entries[0]?.click())
  expect(container.querySelector('input')?.value).toBe('Order the rope')
})
