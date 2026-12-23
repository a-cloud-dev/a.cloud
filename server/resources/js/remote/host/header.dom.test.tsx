import { act } from 'react'
import { afterEach, expect, test, vi } from 'vitest'
import type { WireNode } from '@a-cloud/ui/protocol'
import { cleanup, click, draw } from './testing.dom.tsx'

afterEach(() => {
  cleanup()
  vi.restoreAllMocks()
})

const header: WireNode[] = [
  [2, 'AppHeader', { title: 'Inbox' }, [], [3, 4, 5]],
  [3, 'Text', {}, [], ['Unread']],
  [4, 'Spacer', {}, [], []],
  [5, 'IconButton', { icon: 'reply', label: 'Reply' }, ['press'], []],
]

test('actions stand at the right edge, behind everything the shell says itself', async () => {
  await draw(header)
  const drawn = document.querySelector('[data-slot="app-header"]')

  expect(drawn?.lastElementChild?.querySelector('[aria-label="Reply"]')).not.toBeNull()
  expect(drawn?.lastElementChild?.textContent).not.toContain('Unread')
  expect(drawn?.textContent?.indexOf('from Notes')).toBeLessThan(drawn?.textContent?.indexOf('Unread') ?? 0)
  expect(drawn?.querySelector('[aria-label="Reply"] svg')).not.toBeNull()
})

const heading: WireNode[] = [
  [2, 'AppHeader', { title: 'June' }, [], [3, 4, 5, 6, 7]],
  [3, 'Spacer', {}, [], []],
  [4, 'Button', { variant: 'filled' }, ['press'], ['New event']],
  [5, 'Button', {}, ['press'], ['Meet now']],
  [6, 'Menu', { label: 'Calendar', items: [{ id: 'print', label: 'Print' }] }, ['choose'], []],
  [7, 'IconButton', { icon: 'arrow-right', label: 'Next month' }, ['press'], []],
]

const fitting = (buttons: number) => {
  vi.spyOn(HTMLElement.prototype, 'clientWidth', 'get').mockReturnValue(buttons * 100)
  vi.spyOn(HTMLElement.prototype, 'scrollWidth', 'get').mockImplementation(function (this: HTMLElement) {
    return this.querySelectorAll('button').length * 100
  })
}

const head = () => [...document.querySelectorAll('[data-slot="app-header"] button')].map((one) => one.getAttribute('aria-label') ?? one.textContent)
const entries = () => [...document.querySelectorAll('[role="menuitem"]')].map((one) => one.textContent)
const openMore = () => act(async () => void document.querySelector('[aria-label="More"]')?.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, button: 0 })))

test('everything stands in the head where it fits', async () => {
  fitting(4)
  await draw(heading)

  expect(head()).toEqual(['New event', 'Meet now', 'Calendar', 'Next month'])
})

test('what does not fit goes into a menu by itself, and the main button stays', async () => {
  fitting(2)
  const { sent } = await draw(heading)

  expect(head()).toEqual(['New event', 'More'])
  await openMore()
  expect(entries()).toEqual(['Meet now', 'Print', 'Next month'])
  await click([...document.querySelectorAll('[role="menuitem"]')][2])
  expect(sent).toEqual([['press', null]])
  await openMore()
  await click([...document.querySelectorAll('[role="menuitem"]')][1])
  expect(sent.at(-1)).toEqual(['choose', 'print'])
})
