import { act, createElement } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, test, vi } from 'vitest'
import { Button, Page, TextField, useState } from '@a-cloud/ui'
import { definePlugin, servePlugin } from '@a-cloud/ui/runtime'
import { guestMessage } from '@a-cloud/ui/protocol'
import * as v from 'valibot'
import { RemoteView } from './RemoteView.tsx'
import { sessionFor, type Load, type PluginRef } from './session.ts'

vi.mock('@inertiajs/react', async (original) => ({
  ...(await original<typeof import('@inertiajs/react')>()),
  Head: () => null,
  usePage: () => ({ props: {}, url: '/apps/sheets' }),
  router: { on: () => () => undefined, visit: vi.fn() },
}))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

function Sheet() {
  const [text, setText] = useState('')
  const [isKept, setKept] = useState(true)
  const write = (next: string) => {
    setText(next)
    setKept(false)
  }
  return createElement(Page, { title: 'Sheet', unsaved: !isKept }, createElement(TextField, { label: 'Words', value: text, onChange: write }), createElement(Button, { onPress: () => setKept(true), children: 'Keep' }))
}

const app = { views: { sheet: Sheet } }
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
const field = () => document.querySelector('input')

async function opened() {
  sessionFor(older, load)
  const root = createRoot(document.body.appendChild(document.createElement('div')))
  stops.push(() => act(() => root.unmount()))
  const shown = { view: 'sheet', data: {}, errors: {}, locale: 'en' }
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
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(input, value)
    input.dispatchEvent(new Event('input', { bubbles: true }))
  })
  await settle()
}

const keep = async () => {
  await act(async () => [...document.querySelectorAll('button')].find((found) => found.textContent === 'Keep')?.click())
  await settle()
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

  expect(sessionFor(newer).plugin.digest).toBe('newer')
})
