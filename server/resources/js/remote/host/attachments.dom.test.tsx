import { act } from 'react'
import { afterEach, beforeAll, expect, test, vi } from 'vitest'
import { safeParse } from 'valibot'
import { contract } from '@a-cloud/ui/contract'
import { cleanup, click, draw } from './testing.dom.tsx'

const saved = vi.hoisted((): string[][] => [])
vi.mock('@inertiajs/react', async (original) => ({ ...(await original<typeof import('@inertiajs/react')>()), Head: () => null }))
vi.mock('@/http/download', () => ({ triggerDownload: (...told: string[]) => saved.push(told) }))

beforeAll(async () => void (await import('./attachments.tsx')), 60_000)
afterEach(() => {
  cleanup()
  saved.length = 0
})

const QUAY = { id: '1', name: 'Quay.jpg', size: 48_000, picture: 'quay-small', file: 'quay' }
const CRANE = { id: '2', name: 'Crane.png', picture: 'crane-small' }
const PLAN = { id: '3', name: 'Berths.pdf', size: 1_200_000, type: 'application/pdf', file: 'plan', note: 'Pia Nord' }
const FILES = { 'quay-small': '/apps/notes/files/q1', quay: '/apps/notes/files/q2', plan: '/apps/notes/files/p' }
const place = (props: object, events: string[] = [], files: Record<string, string> = FILES) => draw([[2, 'Attachments', { files: [QUAY, CRANE, PLAN], ...props }, events, []]], files)
const labelled = (name: string) => document.querySelector<HTMLElement>(`[aria-label="${name}"]`)
const pressed = (name: string) => document.querySelector<HTMLElement>(`[title="${name}"] [data-slot="tile"]`)
const entry = (name: string) => [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')].find((one) => one.textContent === name) ?? null
const openMenu = async (name: string) => {
  const trigger = labelled(`Actions of ${name}`)
  await act(async () => void trigger?.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, button: 0 })))
}

test('a file has its picture or its kind, its name, its size and a note', async () => {
  const { container } = await place({ label: 'Attached files' })
  expect(container.querySelector('ul')?.getAttribute('aria-label')).toBe('Attached files')
  expect(pressed('Quay.jpg')?.querySelector('img')?.getAttribute('src')).toBe('/apps/notes/files/q1')
  expect(pressed('Berths.pdf')?.querySelector('[data-kind]')?.getAttribute('data-kind')).toBe('pdf')
  expect(pressed('Crane.png')?.querySelector('[data-kind]')?.getAttribute('data-kind')).toBe('image')
  expect(pressed('Berths.pdf')?.textContent).toBe('Berths.pdf1.2 MB · Pia Nord')
})

test('a picture opens large, the next one is one key further, and the app is told of both', async () => {
  const { sent } = await place({}, ['open'])
  await click(pressed('Quay.jpg'))
  expect(document.querySelector('[role="dialog"] img')?.getAttribute('src')).toBe('/apps/notes/files/q1')
  await click(labelled('Download'))
  expect(saved).toEqual([['/apps/notes/files/q2', 'Quay.jpg']])
  await click(labelled('Next picture'))
  expect(document.querySelector('[role="dialog"] img')).toBeNull()
  expect(document.querySelector('[role="dialog"] [role="progressbar"]')).not.toBeNull()
  expect(labelled('Next picture')).toBeNull()
  expect(sent).toEqual([['open', '1'], ['open', '2']])
})

test('a file that is no picture is downloaded on the press, or told to an app that wants it', async () => {
  await place({})
  expect(pressed('Berths.pdf')?.getAttribute('href')).toBe('/apps/notes/files/p')
  expect(pressed('Berths.pdf')?.hasAttribute('download')).toBe(true)
  cleanup()
  const { sent } = await place({}, ['open'])
  await click(pressed('Berths.pdf'))
  expect(sent).toEqual([['open', '3']])
  expect(document.querySelector('[role="dialog"]')).toBeNull()
  await openMenu('Berths.pdf')
  await click(entry('Download'))
  expect(saved).toEqual([['/apps/notes/files/p', 'Berths.pdf']])
})

test('removing is a cross where it is all there is, and the last entry of the menu where there is more', async () => {
  const { sent } = await place({ files: [PLAN] }, ['remove'])
  await click(labelled('Remove Berths.pdf'))
  expect(sent).toEqual([['remove', '3']])
  cleanup()
  const full = await place({ files: [PLAN], as: 'rows', menu: [{ id: 'keep', label: 'Save to Files' }] }, ['remove', 'choose'])
  await openMenu('Berths.pdf')
  await click(entry('Save to Files'))
  await openMenu('Berths.pdf')
  await click(entry('Remove'))
  expect(full.sent).toEqual([['choose', { id: 'keep', file: '3' }], ['remove', '3']])
  expect(safeParse(contract.Attachments.events.choose, full.sent[0]?.[1]).success).toBe(true)
})

test('nothing is taken away while it is disabled, and no files are nothing at all', async () => {
  await place({ disabled: true }, ['remove'])
  expect(labelled('Remove Berths.pdf')).toBeNull()
  cleanup()
  expect((await place({ files: [], label: 'Attached files' })).container.querySelector('ul')).toBeNull()
})

test('a file of Files opens there, says so in its menu, and shows its small picture', async () => {
  await place({ files: [{ id: '4', name: 'Pier.jpg', node: '41', version: 'a1' }] }, ['remove'])
  expect(pressed('Pier.jpg')?.getAttribute('href')).toBe('/files/search?q=Pier.jpg&open=41')
  expect(pressed('Pier.jpg')?.hasAttribute('download')).toBe(false)
  expect(pressed('Pier.jpg')?.querySelector('img')?.getAttribute('src')).toBe('/files/41/thumbnail?size=256&v=a1')
  await openMenu('Pier.jpg')
  expect([...document.querySelectorAll('[role="menuitem"]')].map((one) => one.textContent)).toEqual(['Open in Files', 'Remove'])
})
