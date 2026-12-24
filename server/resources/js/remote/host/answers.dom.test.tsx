import { act, createElement, StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, test, vi } from 'vitest'
import * as v from 'valibot'
import { NavItem, NavSection, Page } from '@a-cloud/ui'
import { guestMessage } from '@a-cloud/ui/protocol'
import { servePlugin, type Plugin } from '@a-cloud/ui/runtime'
import { NAV_SLOT, slotTarget } from '@/ui/hooks/slot'
import { PluginNavigation } from './navigation.tsx'
import { RemoteView } from './RemoteView.tsx'
import { sessionFor, type Load, type PluginRef, type Shown } from './session.ts'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

vi.mock('@inertiajs/react', async (original) => ({ ...(await original<typeof import('@inertiajs/react')>()), Head: () => null }))

const Side = ({ name = '' }: { name?: string }) =>
  createElement(Page, { title: name }, createElement(NavSection, { title: 'Projects' }, createElement(NavItem, { label: name, to: '/a' })))

const guest: Plugin = { views: { Side } }

const inThisPage: Load = () =>
  Promise.resolve((listener) => {
    const { port1, port2 } = new MessageChannel()
    port1.onmessage = (event) => listener.message(v.parse(guestMessage, JSON.parse(event.data)))
    servePlugin(guest, port2)
    return { post: (message) => port1.postMessage(message), destroy: () => port1.close() }
  })

const shown = (name: string): Shown => ({ view: 'Side', data: { name }, errors: {}, locale: 'en' })

let cleanup = () => {}

afterEach(() => cleanup())

const settle = () => act(() => new Promise<void>((resolve) => setTimeout(resolve, 60)))

function stage(id: string) {
  const plugin: PluginRef = { id, name: 'Projects', icon: 'board', nav: [], bundle: `/apps/${id}/bundle/x.js`, digest: id }
  const session = sessionFor(plugin, inThisPage)
  const side = document.createElement('div')
  const main = document.createElement('div')
  document.body.append(side, main)
  const root = createRoot(main)
  act(() => slotTarget(NAV_SLOT)(side))
  cleanup = () => {
    act(() => root.unmount())
    act(() => slotTarget(NAV_SLOT)(null))
    session.destroy()
    side.remove()
    main.remove()
  }
  const show = (name: string) =>
    act(() =>
      root.render(
        <StrictMode>
          <RemoteView plugin={plugin} shown={shown(name)} />
          <PluginNavigation plugin={plugin} />
        </StrictMode>,
      ),
    )
  const sections = () => [...side.querySelectorAll('section')].map((section) => [...section.querySelectorAll('a')].map((link) => link.textContent).join())
  return { session, show, sections }
}

describe('the last answer of a page replaces everything', () => {
  test('under strict mode', async () => {
    const page = stage('strict')
    await page.show('first')
    await settle()

    expect(page.sections()).toEqual(['first'])
  })

  test('when a second answer comes before the first is drawn', async () => {
    const page = stage('quick')
    await page.show('first')
    await page.show('second')
    await settle()

    expect(page.sections()).toEqual(['second'])
  })

  test('when the page is mounted again while it is shown', async () => {
    const page = stage('again')
    await page.show('first')
    await settle()
    act(() => page.session.mount(shown('second')))
    act(() => page.session.mount(shown('third')))
    await settle()

    expect(page.sections()).toEqual(['third'])
  })

  test('when the plugin is started again', async () => {
    const page = stage('restart')
    await page.show('first')
    await settle()
    act(() => page.session.retry())
    await settle()

    expect(page.sections()).toEqual(['first'])
  })
})
