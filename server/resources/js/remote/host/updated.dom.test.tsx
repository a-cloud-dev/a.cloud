import { act, createElement } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, test, vi } from 'vitest'
import { Button, Page, Text, TextField, useState } from '@a-cloud/ui'
import { definePlugin, servePlugin } from '@a-cloud/ui/runtime'
import { guestMessage, type WireNode } from '@a-cloud/ui/protocol'
import * as v from 'valibot'
import { applyCommit, emptyTree } from '@a-cloud/ui/check'
import { holdsWork } from './kept.ts'
import { RemoteView } from './RemoteView.tsx'
import { sessionFor, type Load, type PluginRef } from './session.ts'

vi.mock('@inertiajs/react', async (original) => ({
  ...(await original<typeof import('@inertiajs/react')>()),
  Head: () => null,
  usePage: () => ({ props: {}, url: '/apps/sheets' }),
  router: { on: () => () => undefined, visit: vi.fn() },
}))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

function Note() {
  const [text, setText] = useState('')
  const [kept, setKept] = useState('')
  return createElement(Page, { title: 'Note' }, createElement(TextField, { label: 'Words', multiline: true, value: text, onChange: setText, onCommit: setKept }), createElement(Text, { children: `Kept: ${kept}` }))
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

const app = { views: { note: Note, sheet: Sheet } }
definePlugin(app)

const older: PluginRef = { id: 'sheets', name: 'Sheets', icon: 'note', nav: [], bundle: '/apps/sheets/bundle/x.js', digest: 'older' }
const newer: PluginRef = { ...older, digest: 'newer' }
const stops: (() => void)[] = []

vi.stubGlobal('fetch', () => new Promise(() => undefined))

const load: Load = async () => (listener) => {
  const { port1, port2 } = new MessageChannel()
  port1.onmessage = ({ data }: MessageEvent<string>) => listener.message(v.parse(guestMessage, JSON.parse(data)))
  servePlugin(app, port2)
  return { post: (message) => port1.postMessage(message), destroy: () => port1.close() }
}

afterEach(() => {
  stops.splice(0).forEach((stop) => stop())
  sessionFor(newer).destroy()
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

async function writing() {
  const view = await opened('note')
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

test('an update comes when nobody has written for a minute', async () => {
  await writing()

  const now = performance.now()
  vi.spyOn(performance, 'now').mockReturnValue(now + 60_001)
  expect(edition()).toBe('newer')
  vi.mocked(performance.now).mockRestore()
})

test('a text that several people share takes the update at once, also while somebody writes', async () => {
  await writing()
  const nodes: WireNode[] = [[1, 'Page', { title: 'x' }, [], [2]], [2, 'RichText', { label: 'Text', value: { type: 'doc', content: [{ type: 'paragraph' }] }, session: { kind: 'draft', id: '1' } }, ['change'], []]]
  const tree = applyCommit(emptyTree, { nodes, roots: [1] }, () => true)
  const session = sessionFor(older)

  expect(holdsWork(session)).toBe(true)
  expect(holdsWork({ ...session, state: () => ({ ...session.state(), tree }) })).toBe(false)
})
