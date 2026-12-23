import { act, createElement } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, test, vi } from 'vitest'
import { Button, DockWindow, Page, Text, useShared, useVisit } from '@a-cloud/ui'
import { definePlugin, servePlugin } from '@a-cloud/ui/runtime'
import { guestMessage } from '@a-cloud/ui/protocol'
import * as v from 'valibot'
import { RemoteView } from './RemoteView.tsx'
import { sessionFor, type Load, type PluginRef } from './session.ts'
import { PluginWindows } from './windows.tsx'
import { WindowHost } from './WindowHost.tsx'
import { forget, heldNow } from './kept.ts'

type Arrive = (event: { detail: { page: { props: object } } }) => void

const inertia = vi.hoisted(() => ({ navigate: new Set<Arrive>(), visit: vi.fn() }))

vi.mock('@inertiajs/react', async (original) => ({
  ...(await original<typeof import('@inertiajs/react')>()),
  Head: () => null,
  usePage: () => ({ props: { me: { id: 1 } }, url: '/apps/eggs' }),
  router: {
    on: (name: string, run: Arrive) => {
      if (name === 'navigate') inertia.navigate.add(run)
      return () => inertia.navigate.delete(run)
    },
    visit: (url: string, options?: { onFinish?: () => void }) => {
      inertia.visit(url, options)
      options?.onFinish?.()
    },
    reload: () => undefined,
  },
}))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

function Kitchen() {
  const [, setRunning] = useShared('running', false)
  return createElement(Page, { title: 'Kitchen' }, createElement(Button, { onPress: () => setRunning(true), children: 'Boil an egg' }))
}

function Egg() {
  const [isRunning, setRunning] = useShared('running', false)
  const [answer, setAnswer] = useShared('answer', '')
  const visit = useVisit()
  if (!isRunning) return null
  return createElement(
    DockWindow,
    { title: 'Egg timer', keep: { to: '/kitchen' }, onClose: () => setRunning(false) },
    createElement(Text, null, `answer ${answer}`),
    createElement(Button, { onPress: () => void visit('post', '/done').then((errors) => setAnswer(errors['visit'] ?? 'sent')), children: 'Done' }),
  )
}

const eggs = { views: { kitchen: Kitchen }, windows: Egg }
definePlugin(eggs)

const plugin: PluginRef = { id: 'eggs', name: 'Eggs', icon: 'note', nav: [], bundle: '/apps/eggs/bundle/x.js', digest: 'x' }
const stops: (() => void)[] = []

const load: Load = async () => (listener) => {
  const { port1, port2 } = new MessageChannel()
  port1.onmessage = ({ data }: MessageEvent<string>) => listener.message(v.parse(guestMessage, JSON.parse(data)))
  servePlugin(eggs, port2)
  return { post: (message) => port1.postMessage(message), destroy: () => port1.close() }
}

afterEach(() => {
  stops.splice(0).forEach((stop) => stop())
  forget()
  sessionFor(plugin).close()
  document.body.replaceChildren()
  inertia.visit.mockClear()
})

const settle = () => act(() => new Promise<void>((resolve) => setTimeout(resolve, 60)))
const button = (name: string) => [...document.querySelectorAll('button')].find((found) => (found.getAttribute('aria-label') ?? found.textContent) === name)
const press = async (name: string) => {
  await act(async () => void button(name)?.click())
  await settle()
}
const shownWindow = () => document.querySelector<HTMLElement>('[data-slot="dock-window"]')
const pill = () => document.querySelector('[data-slot="running-pill"]')

async function app() {
  sessionFor(plugin, load)
  const container = document.createElement('div')
  document.body.append(container)
  const root = createRoot(container)
  const show = async (isThere: boolean) => {
    await act(async () =>
      root.render(
        <>
          {isThere ? (
            <>
              <RemoteView plugin={plugin} shown={{ view: 'kitchen', data: {}, errors: {}, locale: 'en' }} />
              <PluginWindows plugin={plugin} />
            </>
          ) : null}
          <WindowHost />
        </>,
      ),
    )
    await settle()
  }
  stops.push(() => act(() => root.unmount()))
  await show(true)
  return { show }
}

async function running() {
  const view = await app()
  await press('Boil an egg')
  await view.show(false)
  return view
}

test('a kept window stays the same element while another app is shown, as a pill that leads back', async () => {
  const view = await app()
  await press('Boil an egg')
  const open = shownWindow()
  expect(pill()).toBeNull()

  await view.show(false)
  expect(shownWindow()).toBe(open)
  expect(open?.hasAttribute('data-away')).toBe(true)
  expect(pill()?.textContent).toContain('Egg timer')
  expect(pill()?.textContent).toContain('Eggs')
  await press('Back to Egg timer')
  expect(inertia.visit.mock.calls.at(-1)?.[0]).toBe('/apps/eggs/kitchen')

  await view.show(true)
  expect(shownWindow()).toBe(open)
  expect(open?.hasAttribute('data-away')).toBe(false)
  expect(pill()).toBeNull()
})

test('the pill ends it, and nothing of it is left', async () => {
  await running()
  await press('End Egg timer')
  await act(() => new Promise<void>((resolve) => setTimeout(resolve, 600)))
  expect(shownWindow()).toBeNull()
  expect(pill()).toBeNull()
  expect(heldNow()).toHaveLength(0)
})

test('it ends when the app is gone for this person or somebody else signs in', async () => {
  await running()
  const arrive = (props: object) => act(async () => inertia.navigate.forEach((run) => run({ detail: { page: { props } } })))
  await arrive({ me: { id: 1 }, installedApps: [{ id: 'eggs' }] })
  expect(pill()).not.toBeNull()
  await arrive({ me: { id: 1 }, installedApps: [] })
  expect(pill()).toBeNull()
  expect(shownWindow()).toBeNull()
})

test('a kept window cannot take the person to another page', async () => {
  await running()
  await press('Done')
  expect(inertia.visit).not.toHaveBeenCalled()
  expect(shownWindow()?.textContent).toContain('answer away')
})
