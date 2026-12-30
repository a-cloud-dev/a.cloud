import { act, createElement } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, beforeAll, expect, test, vi } from 'vitest'
import { Button, DockWindow, Page, TextField, useShared, useVisit } from '@a-cloud/ui'
import { definePlugin, servePlugin } from '@a-cloud/ui/runtime'
import { guestMessage } from '@a-cloud/ui/protocol'
import * as v from 'valibot'
import { prepareLateParts } from './lateParts.ts'
import { RemoteView } from './RemoteView.tsx'
import type { Load, PluginRef } from './session.ts'
import { sessionFor } from './sessionFor.ts'
import { PluginWindows } from './windows.tsx'
import { WindowHost } from './WindowHost.tsx'
import { forget } from './kept.ts'

type Before = (event: { detail: { visit: { url: URL; method: string } }; preventDefault: () => void }) => void

const inertia = vi.hoisted(() => ({ before: new Set<Before>(), navigate: new Set<(event: { detail: { page: { props: object } } }) => void>(), visit: vi.fn(), props: { me: { id: 1 } } }))

vi.mock('@inertiajs/react', async (original) => ({
  ...(await original<typeof import('@inertiajs/react')>()),
  Head: () => null,
  usePage: () => ({ props: inertia.props, url: '/apps/notes' }),
  router: {
    on: (name: 'before' | 'navigate', run: never) => {
      inertia[name].add(run)
      return () => inertia[name].delete(run)
    },
    visit: (url: string, options: { onFinish?: () => void }) => {
      inertia.visit(url, options)
      options.onFinish?.()
    },
  },
}))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

beforeAll(prepareLateParts)

function Home({ label }: { label: string }) {
  const [, setOpen] = useShared('open', false)
  return createElement(Page, { title: label }, createElement(Button, { onPress: () => setOpen(true), children: 'Compose' }))
}

function Writing() {
  const [open] = useShared('open', false)
  const [text, setText] = useShared('text', '')
  const visit = useVisit()
  if (!open) return null
  return createElement(
    DockWindow,
    { title: 'New message', unsaved: text !== '' },
    createElement(TextField, { label: 'Subject', value: text, onChange: setText }),
    createElement(Button, { onPress: () => void visit('post', '/send', { text }), children: 'Send' }),
  )
}

const windowed = { views: { home: Home, other: Home }, windows: Writing }
definePlugin(windowed)

const plugin: PluginRef = { id: 'notes', name: 'Notes', icon: 'note', nav: [], bundle: '/apps/notes/bundle/x.js', digest: 'x' }
const stops: (() => void)[] = []

const load: Load = (_plugin, listener) => {
  const { port1, port2 } = new MessageChannel()
  port1.onmessage = ({ data }: MessageEvent<string>) => listener.message(v.parse(guestMessage, JSON.parse(data)))
  servePlugin(windowed, port2)
  return { post: (message) => port1.postMessage(message), destroy: () => port1.close() }
}

afterEach(() => {
  stops.splice(0).forEach((stop) => stop())
  sessionFor(plugin).close()
  forget()
  document.body.replaceChildren()
  inertia.visit.mockClear()
  inertia.props = { me: { id: 1 } }
})

const settle = () => act(() => new Promise<void>((resolve) => setTimeout(resolve, 60)))
const button = (name: string) => [...document.querySelectorAll('button')].find((found) => found.textContent === name)
const field = () => document.querySelector<HTMLInputElement>('[data-slot="dock-window"] input')
const press = async (name: string) => {
  await act(async () => void button(name)?.click())
  await settle()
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

async function app() {
  const session = sessionFor(plugin, load)
  const container = document.createElement('div')
  document.body.append(container)
  const root = createRoot(container)
  const show = async (view: string | null) => {
    await act(async () =>
      root.render(
        <>
          {view === null ? null : (
            <>
              <RemoteView key={view} plugin={plugin} shown={{ view, data: { label: view }, errors: {}, locale: 'en' }} />
              <PluginWindows plugin={plugin} />
            </>
          )}
          <WindowHost />
        </>,
      ),
    )
    await settle()
  }
  stops.push(() => act(() => root.unmount()))
  await show('home')
  return { show, session }
}

test('a window keeps its text and cursor while another view is shown, and loses no message', async () => {
  const view = await app()
  await press('Compose')
  await type('Plans for May')
  const input = field()
  input?.focus()
  input?.setSelectionRange(3, 3)

  await view.show('other')
  expect(field()).toBe(input)
  expect(document.activeElement).toBe(input)
  expect(input?.selectionStart).toBe(3)
  expect(input?.value).toBe('Plans for May')

  await type('Plans for June')
  await press('Send')
  expect(inertia.visit.mock.calls.at(-1)).toMatchObject(['/apps/notes/send', { data: { text: 'Plans for June' } }])
  await view.show('home')
  expect(field()?.value).toBe('Plans for June')
})

const leave = async (path: string, method = 'get') => {
  const preventDefault = vi.fn()
  await act(async () => inertia.before.forEach((run) => run({ detail: { visit: { url: new URL(path, location.origin), method } }, preventDefault })))
  return preventDefault
}

test('leaving the app asks first when a window holds something unsaved', async () => {
  await app()
  await press('Compose')
  expect((await leave('/files')).mock.calls).toHaveLength(0)
  await type('Draft')
  expect((await leave('/apps/notes/other')).mock.calls).toHaveLength(0)

  expect((await leave('/files')).mock.calls).toHaveLength(1)
  await press('Cancel')
  expect(inertia.visit).not.toHaveBeenCalled()
  expect(field()?.value).toBe('Draft')

  await leave('/files')
  await press('Leave')
  expect(inertia.visit.mock.calls.at(-1)?.[0]).toContain('/files')
})

const unloading = () => {
  const event = new Event('beforeunload', { cancelable: true })
  window.dispatchEvent(event)
  return event.defaultPrevented
}

const arrive = (props: object) => act(async () => inertia.navigate.forEach((run) => run({ detail: { page: { props } } })))

async function leftWithBack() {
  const view = await app()
  await press('Compose')
  await type('Draft')
  await view.show(null)
  return view
}

test('after the browser went back to another app, what was written is there on return', async () => {
  const view = await leftWithBack()
  expect(field()).toBeNull()
  expect(unloading()).toBe(true)
  expect((await leave('/files')).mock.calls).toHaveLength(0)

  await view.show('home')
  expect(field()?.value).toBe('Draft')
})

test('signing out while something is kept asks, and the request is sent as it was', async () => {
  const view = await leftWithBack()
  expect((await leave('/logout', 'post')).mock.calls).toHaveLength(1)
  await settle()
  await press('Leave')

  expect(inertia.visit.mock.calls.at(-1)).toMatchObject([`${location.origin}/logout`, { method: 'post' }])
  expect(unloading()).toBe(false)
  await view.show('home')
  expect(field()).toBeNull()
})

test('what one person wrote is never offered to another', async () => {
  const view = await leftWithBack()
  await arrive({})
  expect(unloading()).toBe(true)
  await arrive({ me: { id: 2 } })
  inertia.props = { me: { id: 2 } }

  await view.show('home')
  expect(field()).toBeNull()
})

test('leaving on purpose discards, and nothing is left on return', async () => {
  const view = await app()
  await press('Compose')
  await type('Draft')
  await leave('/files')
  await press('Leave')
  await view.show(null)

  expect(unloading()).toBe(false)
  await view.show('home')
  expect(field()).toBeNull()
})

test('an update of the app does not take away what is being written', async () => {
  const view = await leftWithBack()

  expect(sessionFor({ ...plugin, digest: 'newer' }, load)).toBe(view.session)
})
