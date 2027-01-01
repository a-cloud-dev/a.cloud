import { router } from '@inertiajs/react'
import { act } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import type { AdminAppView, AppWithdrawalView } from '@/types/api'
import { OnSwitch, Withdrawn } from './Withdrawn'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

let root: Root

beforeEach(() => {
  const container = document.createElement('div')
  document.body.append(container)
  root = createRoot(container)
})

afterEach(async () => {
  await act(async () => root.unmount())
  document.body.replaceChildren()
  vi.restoreAllMocks()
})

const stopped: AppWithdrawalView = { version: '1.0.0', reason: 'It loses mail.', isStopped: true, isOverruled: false }

const app = (changes: Partial<AdminAppView>): AdminAppView => ({
  card: { id: 'tides', name: 'Tides', summary: '', category: '', version: '1.0.0', iconUrl: null, screenshot: null, state: 'installed', isOff: true, openUrl: null, needs: [], needsUpdate: false, cannotStart: false, needsCloud: null, mustChooseSource: false },
  installedVersion: '1.0.0', publisher: '', source: null, authorQuestion: null,
  isEnabled: false,
  withdrawn: stopped,
  permissions: [],
  subscriptions: [],
  turnedOff: [],
  worksWithout: [],
  versions: [],
  secrets: [],
  secretHosts: [],
  keys: [],
  servers: [],
  settings: [],
  opens: [],
  begins: [],
  reading: null,
  management: { managed: null, stop: null, ended: [] },
  revision: 1,
  ...changes,
})

const press = (element: HTMLElement | null | undefined) => act(async () => element?.click())
const button = (label: string) => [...document.querySelectorAll('button')].find((one) => one.textContent === label)

test('a stopped app says why and asks before it is turned on again', async () => {
  const put = vi.spyOn(router, 'put').mockImplementation(() => undefined)
  const shown = app({})
  await act(async () =>
    root.render(
      <>
        <Withdrawn app={shown} />
        <OnSwitch app={shown} />
      </>,
    ),
  )
  expect(document.body.textContent).toContain('Reason: It loses mail.')

  await press(document.querySelector<HTMLElement>('[role="switch"]'))
  expect(put).not.toHaveBeenCalled()
  await press(button('Turn on anyway'))

  expect(put).toHaveBeenCalledWith('/admin/apps/tides/enabled', { enabled: true, despiteWithdrawal: '1.0.0' }, { preserveScroll: true })
})

test('an app with a warning is turned on without a question', async () => {
  const put = vi.spyOn(router, 'put').mockImplementation(() => undefined)
  await act(async () => root.render(<OnSwitch app={app({ withdrawn: { ...stopped, isStopped: false } })} />))

  await press(document.querySelector<HTMLElement>('[role="switch"]'))

  expect(put).toHaveBeenCalledWith('/admin/apps/tides/enabled', { enabled: true, despiteWithdrawal: undefined }, { preserveScroll: true })
})
