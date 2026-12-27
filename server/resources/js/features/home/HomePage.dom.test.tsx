import { act, createElement } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { entryOf } from '@/test-utils'
import type { AgendaEntry, HomeView } from '@/types/api'
import { HomePage } from './HomePage'

const page = vi.hoisted(() => ({ reload: vi.fn(), props: { installedApps: [{ id: 'notes', name: 'Notes', logo: null, apps: [] }], me: { displayName: 'Ada', timeZone: 'Asia/Tokyo' } } }))

vi.mock('@inertiajs/react', async (original) => ({ ...(await original<object>()), Head: () => null, usePage: () => ({ props: page.props, url: '/home' }), router: { on: () => () => undefined, reload: page.reload } }))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const home: HomeView = { waiting: null, recent: null, notes: null, startPage: 'home' }
const entry = (over: Partial<AgendaEntry>): AgendaEntry => ({ app: 'notes', title: 'A walk', detail: 'at the lake', href: '/apps/notes/1', startsAt: null, isOngoing: false, ...over })

describe('what somebody goes on with', () => {
  it('shows each picture under the address of its content, so that a later visit needs no answer', () => {
    const photo = entryOf({ id: 7, name: 'lake.png', etag: 'e1', hasThumbnail: true })
    const holder = document.createElement('div')
    act(() => createRoot(holder).render(createElement(HomePage, { home: { ...home, recent: [photo] } })))
    expect(holder.querySelector('#home-continue ~ ul img')?.getAttribute('src')).toBe('/files/7/thumbnail?size=256&v=e1')
  })
})

function shown(agenda?: AgendaEntry[]): HTMLElement {
  const holder = document.createElement('div')
  act(() => createRoot(holder).render(createElement(HomePage, { home, agenda })))
  return holder
}

beforeEach(() => page.reload.mockClear())
afterEach(() => vi.useRealTimers())

describe('the day on the start page', () => {
  it('is asked for after the page is there, with the time zone of the browser', () => {
    const holder = shown()
    expect(holder.querySelector('#home-agenda')).toBeNull()
    expect(page.reload).toHaveBeenCalledTimes(1)
    const tz = Intl.DateTimeFormat().resolvedOptions().timeZone
    expect(page.reload).toHaveBeenCalledWith({ only: ['agenda'], data: { tz }, preserveUrl: true })
  })

  it('says when, what and from which app, in the time zone of the person', () => {
    const nine = Date.UTC(2026, 5, 17) / 1000
    const rows = [...shown([entry({}), entry({ startsAt: nine, detail: '' }), entry({ startsAt: nine - 90_000, isOngoing: true })]).querySelectorAll('[data-slot=item]')]
    expect(rows.map((row) => row.textContent)).toEqual(['All dayA walkat the lakeNotes', '9:00 AMA walkNotes', 'OngoingA walkat the lakeNotes'])
    expect(rows[0]?.querySelector('a')?.getAttribute('href')).toBe('/apps/notes/1')
  })

  it('is asked for again on the next day, once the page is looked at', () => {
    vi.useFakeTimers({ now: new Date(2026, 5, 17, 23, 59) })
    shown()
    act(() => void vi.advanceTimersByTime(30_000))
    expect(page.reload).toHaveBeenCalledTimes(1)
    const visibility = vi.spyOn(document, 'visibilityState', 'get').mockReturnValue('hidden')
    act(() => void vi.advanceTimersByTime(300_000))
    expect(page.reload).toHaveBeenCalledTimes(1)
    visibility.mockRestore()
    act(() => void vi.advanceTimersByTime(60_000))
    expect(page.reload).toHaveBeenCalledTimes(2)
  })

  it('is not there when nothing is on', () => {
    expect(shown([]).querySelector('#home-agenda')).toBeNull()
  })
})
