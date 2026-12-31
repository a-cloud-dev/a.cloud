import { act, createElement, Fragment } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, beforeAll, describe, expect, test, vi } from 'vitest'
import { DockWindow, Page, RichText, Table, Text, useState } from '@a-cloud/ui'
import { definePlugin, servePlugin } from '@a-cloud/ui/runtime'
import { guestMessage } from '@a-cloud/ui/protocol'
import * as v from 'valibot'
import { RemoteView } from './RemoteView.tsx'
import { PluginWindows } from './windows.tsx'
import { WindowHost } from './WindowHost.tsx'
import type { Load, PluginRef } from './session.ts'
import { sessionFor } from './sessionFor.ts'

const before = vi.hoisted(() => new Set<(event: object) => void>())
const letter = vi.hoisted((): { keep?: { to: string } } => ({}))

vi.mock('@inertiajs/react', async (original) => ({
  ...(await original<typeof import('@inertiajs/react')>()),
  Head: () => null,
  usePage: () => ({ props: {}, url: '/apps/sheets' }),
  router: { on: (name: string, listener: (event: object) => void) => {
      if (name === 'before') before.add(listener)
      return () => before.delete(listener)
    }, visit: vi.fn() },
}))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const heard = vi.fn()

function Talk() {
  const [rows, setRows] = useState<string[]>([])
  const add = (row: string) => {
    heard(row)
    setRows([...rows, row])
  }
  return createElement(
    Page,
    { title: 'Talk' },
    createElement(RichText, { label: 'Comment', placeholder: 'Add a comment', value: null, onSave: (doc) => add(JSON.stringify(doc)) }),
    createElement(Table, { label: 'Rows', columns: [{ key: 'row', title: 'Row' }], rows: [], adding: 'Add a row', onAdd: add }),
    createElement(Text, { children: rows.join(', ') }),
  )
}

const Letter = () => createElement(DockWindow, { title: 'Letter', ...letter }, createElement(RichText, { label: 'Letter', placeholder: 'Write a letter', value: null, onSave: (doc) => heard(JSON.stringify(doc)) }))

const app = { views: { sheet: Talk }, windows: Letter }
definePlugin(app)

const older: PluginRef = { id: 'sheets', name: 'Sheets', icon: 'note', nav: [], bundle: '/apps/sheets/bundle/x.js', digest: 'older' }
const newer: PluginRef = { ...older, digest: 'newer' }
const stops: (() => void)[] = []

vi.stubGlobal('fetch', () => new Promise(() => undefined))

const load: Load = (_plugin, listener) => {
  const { port1, port2 } = new MessageChannel()
  port1.onmessage = ({ data }: MessageEvent<string>) => listener.message(v.parse(guestMessage, JSON.parse(data)))
  servePlugin(app, port2)
  return { post: (message) => port1.postMessage(message), destroy: () => port1.close() }
}

const SLOWEST_LOAD = 120_000

beforeAll(async () => void (await import('./richtext.tsx')), SLOWEST_LOAD)

afterEach(() => {
  stops.splice(0).forEach((stop) => stop())
  sessionFor(newer).destroy()
  document.body.replaceChildren()
  heard.mockClear()
  delete letter.keep
})

const settle = () => act(() => new Promise<void>((resolve) => setTimeout(resolve, 60)))
const button = (name: string) => [...document.querySelectorAll('button')].find((one) => one.textContent === name)
const digest = () => sessionFor(newer).plugin.digest

async function opened() {
  sessionFor(older, load)
  const root = createRoot(document.body.appendChild(document.createElement('div')))
  stops.push(() => act(() => root.unmount()))
  const shown = { view: 'sheet', data: {}, errors: {}, locale: 'en' }
  const show = async (plugin: PluginRef) => {
    await act(async () => root.render(createElement(Fragment, null, createElement(RemoteView, { plugin, shown }), createElement(PluginWindows, { plugin }), createElement(WindowHost))))
    await settle()
  }
  await show(older)
  return show
}

async function press(name: string) {
  await vi.waitFor(() => expect(button(name)).toBeDefined(), 5000)
  await act(async () => button(name)?.click())
  await settle()
}

async function comment(words: string, opener = 'Add a comment') {
  await press(opener)
  const editor = await vi.waitFor(() => {
    const found = document.querySelector<HTMLElement>('[contenteditable="true"]')
    if (!found) throw new Error('the editor is not open')
    return found
  }, 5000)
  const paste = Object.assign(new Event('paste', { bubbles: true, cancelable: true }), { clipboardData: { getData: (type: string) => (type === 'text/plain' ? words : ''), files: [], items: [], types: ['text/plain'] } })
  await act(async () => void editor.dispatchEvent(paste))
  await settle()
}

async function line(words: string) {
  const field = document.querySelector<HTMLInputElement>('input[aria-label="Add a row"]')
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(field, words)
    field?.dispatchEvent(new Event('input', { bubbles: true }))
  })
  return field
}

const leaves = async () => {
  const preventDefault = vi.fn()
  const visit = { method: 'get', url: new URL('http://localhost/apps/sheets/other'), only: [], prefetch: false, data: {}, replace: false }
  await act(async () => before.forEach((listener) => listener({ detail: { visit }, preventDefault })))
  return preventDefault.mock.calls.length > 0
}

describe('words the app has not heard yet', () => {
  test('a comment that is being written outlives an update, and is told before the update comes', async () => {
    const show = await opened()
    await comment('Pier 4 is closed')

    await show(newer)
    expect(document.querySelector('[contenteditable="true"]')?.textContent).toBe('Pier 4 is closed')
    expect(digest()).toBe('older')

    await press('Save')
    expect(heard).toHaveBeenCalledTimes(1)
    expect(heard.mock.calls[0]?.[0]).toContain('Pier 4 is closed')
    expect(digest()).toBe('newer')
  })

  test('the update comes when the comment is given up', async () => {
    const show = await opened()
    await comment('Pier 4 is closed')
    await show(newer)

    await press('Cancel')

    expect(heard).not.toHaveBeenCalled()
    expect(digest()).toBe('newer')
  })

  test('an editor that was only opened asks nothing when the page is left, and the update comes once it is left', async () => {
    const show = await opened()
    await press('Add a comment')

    expect(await leaves()).toBe(false)
    await show(newer)
    expect(digest()).toBe('older')

    await act(async () => document.querySelector<HTMLElement>(':focus')?.blur())
    await vi.waitFor(() => expect(digest()).toBe('newer'))
  })

  test('a comment that is being written asks before the page is left', async () => {
    await opened()
    expect(await leaves()).toBe(false)

    await comment('Pier 4 is closed')

    expect(await leaves()).toBe(true)
  })

  test('half a row in the line for a new one outlives an update', async () => {
    const show = await opened()
    const field = await line('Order ro')
    await act(async () => field?.focus())

    await show(newer)
    expect(field?.isConnected && field.value).toBe('Order ro')

    await act(async () => void field?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true })))
    await settle()
    expect(heard.mock.calls).toEqual([['Order ro']])
    expect([digest(), document.activeElement === field]).toEqual(['older', true])

    await act(async () => field?.blur())
    await act(() => new Promise<void>((resolve) => setTimeout(resolve, 400)))
    expect(digest()).toBe('newer')
  })

  test('a letter written in a window outlives an update', async () => {
    const show = await opened()
    await comment('Dear harbour master', 'Write a letter')

    await show(newer)
    expect(document.querySelector('[contenteditable="true"]')?.textContent).toBe('Dear harbour master')
    expect(digest()).toBe('older')

    await press('Save')
    expect(heard.mock.calls[0]?.[0]).toContain('Dear harbour master')
    expect(digest()).toBe('newer')
  })

  test('a letter in a window that closes with the page asks before the page is left', async () => {
    await opened()
    await comment('Dear harbour master', 'Write a letter')

    expect(await leaves()).toBe(true)
  })

  test('a letter in a window that stays open beside other apps does not ask', async () => {
    letter.keep = { to: '/' }
    await opened()
    await comment('Dear harbour master', 'Write a letter')

    expect(await leaves()).toBe(false)
  })
})
