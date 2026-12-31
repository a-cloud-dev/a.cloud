import { act, createElement } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, test, vi } from 'vitest'
import { Button, Page, Text, TextField, useState } from '@a-cloud/ui'
import { definePlugin, servePlugin } from '@a-cloud/ui/runtime'
import { guestMessage } from '@a-cloud/ui/protocol'
import * as v from 'valibot'
import { holdsWork } from './renewal.ts'
import { RemoteView } from './RemoteView.tsx'
import type { Load, PluginRef } from './session.ts'
import { sessionFor } from './sessionFor.ts'

vi.mock('@inertiajs/react', async (original) => ({
  ...(await original<typeof import('@inertiajs/react')>()),
  Head: () => null,
  usePage: () => ({ props: {}, url: '/apps/sheets' }),
  router: { on: () => () => undefined, visit: vi.fn() },
}))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

let label = 'Words'

function Note() {
  const [text, setText] = useState('')
  const [kept, setKept] = useState('')
  return createElement(Page, { title: 'Note' }, createElement(TextField, { label, multiline: true, value: text, onChange: setText, onCommit: setKept }), createElement(Text, { children: `Kept: ${kept}` }))
}

function Sheet() {
  const [text, setText] = useState('')
  const [isKept, setKept] = useState(true)
  const write = (next: string) => {
    setText(next)
    setKept(false)
  }
  return createElement(Page, { title: 'Sheet', unsaved: !isKept }, createElement(TextField, { label: 'Words', value: text, onChange: write }), createElement(Button, { onPress: () => setKept(true), children: 'Keep' }))
}

function Finder() {
  const [text, setText] = useState('')
  return createElement(Page, { title: 'Finder' }, createElement(TextField, { label: 'Words', value: text, onChange: setText }))
}

const app = { views: { note: Note, sheet: Sheet, finder: Finder } }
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

afterEach(() => {
  stops.splice(0).forEach((stop) => stop())
  sessionFor(newer).destroy()
  label = 'Words'
  document.body.replaceChildren()
})

const settle = () => act(() => new Promise<void>((resolve) => setTimeout(resolve, 60)))
const field = () => document.querySelector<HTMLInputElement | HTMLTextAreaElement>('input, textarea')

async function opened(view = 'sheet') {
  sessionFor(older, load)
  const root = createRoot(document.body.appendChild(document.createElement('div')))
  stops.push(() => act(() => root.unmount()))
  const shown = { view, data: {}, errors: {}, locale: 'en' }
  const show = async (plugin: PluginRef) => {
    await act(async () => root.render(createElement(RemoteView, { plugin, shown })))
    await settle()
  }
  await show(older)
  return { show }
}

async function type(value: string) {
  await act(async () => {
    const input = field()
    if (!input) return
    input.focus()
    Object.getOwnPropertyDescriptor(Object.getPrototypeOf(input), 'value')?.set?.call(input, value)
    input.dispatchEvent(new Event('input', { bubbles: true }))
  })
  await settle()
}

const leave = () => act(async () => void field()?.blur())
const wait = (ms: number) => act(() => new Promise<void>((resolve) => setTimeout(resolve, ms)))

const keep = async () => {
  await act(async () => [...document.querySelectorAll('button')].find((found) => found.textContent === 'Keep')?.click())
  await leave()
  await wait(400)
}

test('an update of the app waits until what the page says is unsaved is kept', async () => {
  const { show } = await opened()
  await type('half a sentence')

  await show(newer)
  expect(field()?.value).toBe('half a sentence')
  expect(sessionFor(newer).plugin.digest).toBe('older')

  await keep()
  expect(sessionFor(newer).plugin.digest).toBe('newer')
})

test('a page with nothing to lose takes the update at once', async () => {
  const { show } = await opened()

  await show(newer)
  await settle()

  expect(sessionFor(newer).plugin.digest).toBe('newer')
})

const edition = () => sessionFor(newer).plugin.digest

async function writing(shown = 'note') {
  const view = await opened(shown)
  await type('half a sentence')
  await view.show(newer)
  return view
}

test('an update waits while somebody writes in a field, and comes when they have left it', async () => {
  await writing()
  expect([edition(), field()?.value, document.activeElement === field()]).toEqual(['older', 'half a sentence', true])

  await leave()
  expect([edition(), document.body.textContent]).toEqual(['older', expect.stringContaining('Kept: half a sentence')])

  await wait(400)
  expect(edition()).toBe('newer')
})

test('an update comes after the field is left, also when the server answers right then', async () => {
  const { show } = await writing()

  await leave()
  await show({ ...newer })
  await wait(400)

  expect(edition()).toBe('newer')
})

const HOUR = 60 * 60_000

const anHourLater = () => {
  const now = performance.now()
  vi.spyOn(performance, 'now').mockReturnValue(now + HOUR)
  const reached = edition()
  vi.mocked(performance.now).mockRestore()
  return reached
}

test('an update waits until the field is left, however long nobody writes in it', async () => {
  await writing('finder')

  expect(anHourLater()).toBe('older')
  expect(document.activeElement).toBe(field())

  await leave()
  await wait(400)
  expect(edition()).toBe('newer')
})

test('an update waits for a field that has the keyboard before the first letter', async () => {
  const { show } = await opened('finder')
  await act(async () => field()?.focus())

  await show(newer)

  expect(edition()).toBe('older')
  expect(holdsWork(sessionFor(newer))).toBe(false)
})

test('a field that is taken out of the page holds nothing back', async () => {
  const { show } = await opened('finder')
  const input = document.body.appendChild(document.createElement('input'))
  input.focus()
  await show(newer)
  expect(edition()).toBe('older')

  input.remove()

  expect(edition()).toBe('newer')
})

test('words the app hears only when the field is left outlive any pause', async () => {
  await writing()

  expect(anHourLater()).toBe('older')

  await leave()
  await wait(400)
  expect(edition()).toBe('newer')
})

test('an update waits while the window of the browser is behind another one', async () => {
  await writing('finder')

  await act(async () => void field()?.dispatchEvent(new FocusEvent('focusout', { bubbles: true })))
  await wait(400)

  expect(edition()).toBe('older')
})

test('a text that several people share takes the update at once, also while somebody writes, but a plain field beside it does not', async () => {
  const { show } = await opened('finder')
  const shared = document.body.appendChild(document.createElement('div'))
  shared.dataset.sharedText = ''
  const words = shared.appendChild(document.createElement('textarea'))
  words.focus()
  words.dispatchEvent(new Event('input', { bubbles: true }))
  expect(holdsWork(sessionFor(older))).toBe(false)

  await type('Pier 4')
  await show(newer)

  expect(edition()).toBe('older')
})

test.each(['number', 'date', 'email'])('an update waits while somebody writes in a field of the kind %s', async (kind) => {
  await opened('finder')
  const input = Object.assign(document.createElement('input'), { type: kind })
  document.body.append(input)
  input.focus()

  input.dispatchEvent(new Event('input', { bubbles: true }))

  expect(holdsWork(sessionFor(older))).toBe(true)
})

const developed = (at: number): PluginRef => ({ ...older, digest: `edition${at}`, development: `1.0.0-dev.${at}` })

async function developing() {
  const { show } = await opened('note')
  const develop = async (at: number) => {
    const started = sessionFor(developed(at), load)
    await show(developed(at))
    for (const _ of [1, 2, 3, 4]) await wait(60)
    return started
  }
  await develop(1)
  await type('half a sentence')
  await wait(400)
  expect(field()?.value).toBe('half a sentence')
  return develop
}

test('an edition is started once, also when half a sentence leaves with the old page', async () => {
  const develop = await developing()

  const started = await develop(2)

  expect(sessionFor(developed(2))).toBe(started)
})

test('while an app is developed what was typed stands in its field again after each edition', async () => {
  const develop = await developing()

  for (const at of [2, 3]) {
    const before = field()
    await develop(at)
    expect(field()).not.toBe(before)
    expect(field()?.value).toBe('half a sentence')
  }
  await act(async () => field()?.focus())
  await leave()
  await settle()
  expect(document.body.textContent).toContain('Kept: half a sentence')
})

test('what was typed goes back only into the field with the same name', async () => {
  const develop = await developing()
  label = 'Street'

  await develop(2)

  expect(field()?.value).toBe('')
})

test('what was typed at one address does not come back at another one', async () => {
  const develop = await developing()
  history.pushState(null, '', '/apps/sheets/2')

  await develop(2)

  expect(field()?.value).toBe('')
})
