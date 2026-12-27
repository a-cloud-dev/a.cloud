import { act } from 'react'
import { afterEach, describe, expect, test, vi } from 'vitest'
import type { WireNode } from '@a-cloud/ui/protocol'
import { cleanup, click, draw } from './testing.dom.tsx'

vi.mock('@inertiajs/react', async (original) => ({ ...(await original<typeof import('@inertiajs/react')>()), Head: () => null }))

afterEach(() => {
  cleanup()
  localStorage.clear()
  vi.unstubAllGlobals()
})

const phone = (narrow: boolean) => vi.stubGlobal('matchMedia', (query: string) => ({ matches: narrow, media: query, addEventListener: () => undefined, removeEventListener: () => undefined }))
const one = (type: string, props: object, events: string[] = []): WireNode => [2, type, { ...props }, events, []]
const item = (name: string) => document.querySelector(`[role="treeitem"][aria-label="${name}"]`)

const pages = [
  { key: 'home', title: 'Home', children: true },
  { key: 'plan', parent: 'home', title: 'Plan', children: true },
  { key: 'berths', parent: 'plan', title: 'Berths' },
]

describe('a tree of pages', () => {
  test('opens the way to the page that is shown', async () => {
    await draw([one('Tree', { label: 'Pages', nodes: pages, current: 'berths' })])

    expect(item('Berths')).not.toBeNull()
  })

  test('opens it when the nodes of the way arrive later', async () => {
    const { update } = await draw([one('Tree', { label: 'Pages', nodes: pages.slice(0, 1), current: 'berths' })])

    await update(one('Tree', { label: 'Pages', nodes: pages, current: 'berths' }))

    expect(item('Berths')).not.toBeNull()
  })

  test('lets a branch on the way be closed again', async () => {
    await draw([one('Tree', { label: 'Pages', nodes: pages, current: 'berths' })])

    await click(item('Home')?.querySelector('button[aria-label="Collapse"]'))

    expect(item('Plan')).toBeNull()
  })
})

const crumbs = [
  { label: 'Harbour', to: '/1' },
  { label: 'Plans', to: '/2' },
  { label: 'Winter', to: '/3' },
  { label: 'Piers', to: '/4' },
  { label: 'Berths' },
]
const trail = () => [...document.querySelectorAll('nav[aria-label="Path"] li')].map((entry) => entry.textContent)

describe('the path of a page', () => {
  test('folds the middle of a long one into a menu', async () => {
    phone(false)
    await draw([one('Crumbs', { label: 'Path', items: crumbs })])

    expect(trail()).toEqual(['Harbour', '', 'Piers', 'Berths'])
    expect(document.querySelector('[aria-current="page"]')?.textContent).toBe('Berths')
    expect(document.querySelector('a')?.getAttribute('href')).toBe('/apps/notes/1')
  })

  test('keeps only the page itself beside the menu on a phone', async () => {
    phone(true)
    await draw([one('Crumbs', { label: 'Path', items: crumbs })])

    expect(trail()).toEqual(['', 'Berths'])
  })
})

describe('what a wiki page shows', () => {
  test('a cover in a colour', async () => {
    const { container } = await draw([one('Banner', { colour: '#4f5bd5', alt: 'Cover' })])

    expect(container.querySelector<HTMLElement>('[data-slot="banner"]')?.style.backgroundColor).not.toBe('')
  })

  test('a cover as a picture of the page', async () => {
    const { container } = await draw([one('Banner', { file: 'cover', alt: 'The harbour' })], { cover: '/apps/notes/files/cover' })
    const picture = container.querySelector('img')

    expect([picture?.getAttribute('src'), picture?.alt]).toEqual(['/apps/notes/files/cover', 'The harbour'])
  })

  test('the added and removed words, named for screen readers', async () => {
    const { container } = await draw([one('Diff', { label: 'Changes', before: 'pier closed', after: 'pier open' })])
    await vi.waitFor(async () => {
      await act(async () => undefined)
      if (!container.querySelector('ins')) throw new Error('not drawn yet')
    })

    expect([container.querySelector('del')?.textContent, container.querySelector('ins')?.textContent]).toEqual(['Removed: closed', 'Added: open'])
  })

  test('a note of success', async () => {
    const { container } = await draw([[2, 'Callout', { tone: 'success' }, [], ['Saved']]])

    expect(container.querySelector('[data-slot="callout"]')?.getAttribute('role')).toBe('note')
    expect(container.querySelector('.text-signal-green')).not.toBeNull()
  })

  test('an emoji beside the title, which asks for another', async () => {
    const { sent } = await draw([one('TitleField', { label: 'Title', value: 'Berths', mark: '⚓' }, ['mark', 'commit'])])

    await click(document.querySelector('button[aria-label="Change symbol"]'))

    expect(sent).toEqual([['mark', null]])
  })

  test('the number of comments on their button', async () => {
    await act(async () => undefined)
    await draw([one('IconButton', { icon: 'comment', label: 'Comments', count: 120 }, ['press'])])
    const button = document.querySelector('button[aria-label="Comments, 120"]')

    expect(button?.textContent).toBe('99+')
  })
})
