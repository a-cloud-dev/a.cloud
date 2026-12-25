import { act } from 'react'
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest'
import type { WireNode } from '@a-cloud/ui/protocol'
import { watchBack } from '@/ui/hooks/useBackCloses'
import { cleanup, draw } from './testing.dom.tsx'

vi.mock('@inertiajs/react', async (original) => ({ ...(await original<typeof import('@inertiajs/react')>()), Head: () => null }))

const LIST = '/apps/notes/board'
const text: WireNode = [2, 'Text', {}, [], ['The board']]
const panel: WireNode = [3, 'SidePanel', { label: 'HAR-4', linked: true }, ['close'], []]
const frame = (open: boolean): WireNode => [1, 'Page', { title: 'Board' }, [], open ? [2, 3] : [2]]
const steps = vi.spyOn(history, 'pushState')

const opened = async (address: string) => {
  history.replaceState({}, '', LIST)
  const { sent, update } = await draw([text], {}, { title: 'Board' }, [2])
  history.replaceState({}, '', address)
  steps.mockClear()
  update(panel, frame(true))
  return sent
}

beforeEach(() => void vi.stubGlobal('matchMedia', () => ({ matches: true, addEventListener: () => undefined, removeEventListener: () => undefined })))

afterEach(() => {
  cleanup()
  vi.unstubAllGlobals()
})

describe('back while a panel covers the page of a phone', () => {
  test('closes a panel that was opened without a new address', async () => {
    watchBack()
    const sent = await opened(LIST)

    expect(steps).toHaveBeenCalledTimes(1)
    act(() => void window.dispatchEvent(new PopStateEvent('popstate', { state: null })))
    expect(sent).toEqual([['close', null]])
  })

  test('is left to the browser when the panel has an address of its own', async () => {
    await opened(`${LIST}?issue=HAR-4`)

    expect(document.querySelector('[role="dialog"]')?.textContent).toContain('HAR-4')
    expect(steps).not.toHaveBeenCalled()
  })

  test('leads out of an app that was opened at the address of a panel', async () => {
    history.replaceState({}, '', `${LIST}?issue=HAR-4`)
    steps.mockClear()
    await draw([text, panel], {}, { title: 'Board' }, [2, 3])

    expect(document.querySelector('[role="dialog"]')?.textContent).toContain('HAR-4')
    expect(steps).not.toHaveBeenCalled()
  })
})
