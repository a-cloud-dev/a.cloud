import { act } from 'react'
import { afterEach, describe, expect, test, vi } from 'vitest'
import type { WireNode } from '@a-cloud/ui/protocol'
import { later } from '@/ui/timers'
import { cleanup, click, draw } from './testing.dom.tsx'

vi.mock('@inertiajs/react', async (original) => ({ ...(await original<typeof import('@inertiajs/react')>()), Head: () => null }))

afterEach(() => {
  cleanup()
  document.body.replaceChildren()
})

const page = (children: number[]): WireNode => [1, 'Page', { title: 'x', fill: true }, [], children]
const opener: WireNode = [2, 'Button', {}, ['press'], ['Compose']]
const windowed = (...children: number[]): WireNode => [900, 'Windows', {}, [], children]
const dock = (id: number, title: string, children: number[], size?: string): WireNode => [id, 'DockWindow', { title, ...(size && { size }) }, ['close', 'size'], children]
const subject: WireNode = [10, 'TextField', { label: 'Subject', value: '' }, [], []]
const send: WireNode = [11, 'Button', {}, ['press'], ['Send']]

const windows = () => [...document.querySelectorAll<HTMLElement>('[data-slot="dock-window"]')]
const named = (name: string, at: Element = document.body) => at.querySelector<HTMLButtonElement>(`button[aria-label="${name}"]`)
const field = () => document.querySelector<HTMLInputElement>('[data-slot="dock-window"] input')
const body = () => field()?.closest<HTMLElement>('[data-slot="dock-body"]')
const escape = (on: Element | null) => act(async () => void on?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true })))

const open = () => draw([page([2]), opener, windowed(3), dock(3, 'New message', [10, 11]), subject, send], {}, {})

async function opened() {
  const view = await draw([page([2]), opener, windowed()], {}, {})
  view.container.querySelector('button')?.focus()
  await click(view.container.querySelector('button'))
  await view.update(windowed(3), dock(3, 'New message', [10, 11]), subject, send)
  await act(() => new Promise<void>((resolve) => later(resolve, 20)))
  return view
}

describe('a docked window of a page', () => {
  test('shows its title, whose it is, its content and buttons at the foot', async () => {
    await open()
    const [window] = windows()

    expect(window.getAttribute('role')).toBe('dialog')
    expect(window.getAttribute('aria-label')).toBe('New message')
    expect(window.textContent).toContain('From Notes')
    expect(window.querySelector('footer')?.textContent).toBe('Send')
    expect(body()?.textContent).not.toContain('Send')
  })

  test('made small it keeps what was typed, and the page hears the size', async () => {
    const view = await open()
    const input = field()
    if (input) input.value = 'Plans'
    await click(named('Make small'))

    expect(body()?.hidden).toBe(true)
    expect(field()?.value).toBe('Plans')
    await click(named('Restore'))
    expect(body()?.hidden).toBe(false)
    expect(view.sent).toEqual([
      ['size', 'small'],
      ['size', 'normal'],
    ])
  })

  test('is made large and normal again', async () => {
    const view = await open()
    await click(named('Make large'))
    expect(windows()[0].dataset.size).toBe('large')
    await click(named('Make smaller'))
    expect(windows()[0].dataset.size).toBe('normal')
    expect(view.sent.map(([, size]) => size)).toEqual(['large', 'normal'])
  })

  test('escape makes it smaller step by step and never closes it', async () => {
    const view = await open()
    await click(named('Make large'))
    await escape(field())
    expect(windows()[0].dataset.size).toBe('normal')
    await escape(field())
    expect(windows()[0].dataset.size).toBe('small')
    await escape(windows()[0])
    expect(view.sent.map(([name]) => name)).not.toContain('close')
  })

  test('the close button asks the page', async () => {
    const view = await open()
    await click(named('Close'))

    expect(view.sent).toEqual([['close', null]])
  })

  test('several stand side by side, each with its own size', async () => {
    await draw([page([]), windowed(3, 4), dock(3, 'First', []), dock(4, 'Second', [], 'small')], {}, {})

    expect(document.querySelectorAll('[data-slot="dock"]')).toHaveLength(1)
    expect(windows().map((window) => [window.getAttribute('aria-label'), window.dataset.size])).toEqual([
      ['First', 'normal'],
      ['Second', 'small'],
    ])
  })

  test('one that is opened takes the focus to its first field and gives it back when it goes', async () => {
    const view = await opened()
    expect(document.activeElement).toBe(field())
    await view.update(windowed())

    expect(document.activeElement?.textContent).toBe('Compose')
  })

  test('one that is there from the start takes no focus', async () => {
    await open()

    expect(document.activeElement).toBe(document.body)
  })

  test('the focus goes to the title when it is made small and back to the field when restored', async () => {
    await opened()
    await escape(field())
    expect(document.activeElement?.getAttribute('data-slot')).toBe('dock-title')
    await click(document.activeElement)

    expect(document.activeElement).toBe(field())
  })
})
