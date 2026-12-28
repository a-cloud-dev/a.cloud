import { act } from 'react'
import { beforeEach, expect, test } from 'vitest'
import type { FileEntry, FolderView } from '@/types/api'
import { answerErrors, answerWith, control, draw, press, startPage } from '@/test-page'
import { later } from '@/ui/timers'
import { TransferDialog } from './TransferDialog'
import type { TransferMode } from './dialogState'

const settle = () => act(() => new Promise<void>((done) => void later(done, 20)))

const entry = (id: number, name: string, isDir = false): FileEntry => ({ id, name, isDir, size: 1, mime: isDir ? 'httpd/unix-directory' : 'text/plain', etag: 'e', modifiedAt: 0, createdAt: 0, trashedAt: null, modifiedBy: null, place: null, owner: { id: 1, username: 'ada', displayName: 'Ada' }, canEdit: true, canDelete: true, canShare: true, isShared: false, isMount: false, isStarred: false, hasThumbnail: false })

const ROOT = { id: 1, name: '' }
const PROJECT = { id: 2, name: 'Project' }
const YEAR = { id: 3, name: '2026' }
const OLD = { id: 4, name: 'Old' }

let created: string[] = []
let renamed: string | null = null
let closedToMe: number[] = []

function view(id: number): FolderView {
  const crumbs = id === ROOT.id ? [ROOT] : id === PROJECT.id ? [ROOT, PROJECT] : id === YEAR.id ? [ROOT, PROJECT, YEAR] : [ROOT, PROJECT, { id, name: created[id - 100] ?? '' }]
  const inside = id === ROOT.id ? [PROJECT] : id === PROJECT.id ? [YEAR, OLD, ...created.map((name, index) => ({ id: 100 + index, name }))] : []
  return { folder: entry(id, crumbs.at(-1)?.name ?? '', true), crumbs, entries: inside.map((one) => ({ ...entry(one.id, one.name, true), canEdit: !closedToMe.includes(one.id) })), total: inside.length, next: null }
}

beforeEach(() => {
  startPage()
  created = []
  renamed = null
  closedToMe = []
})

async function open(mode: TransferMode, entries: FileEntry[] = [entry(9, 'notes.txt')]) {
  const seen = answerWith((request) => {
    const folder = /\/files\/folders\/(\d+)\/children/.exec(request.url)
    if (folder) return { status: 200, data: JSON.stringify(view(Number(folder[1]))) }
    if (request.url.endsWith('/files/folders')) created = [...created, renamed ?? JSON.parse(JSON.stringify(request.data)).name]
    return answerErrors({})
  })
  await draw(<TransferDialog entries={entries} mode={mode} startId={PROJECT.id} onClose={() => undefined} />)
  await settle()
  return seen
}

async function typeName(value: string): Promise<void> {
  const input = document.querySelector('input[aria-label="Folder name"]')
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(input, value)
    input?.dispatchEvent(new Event('input', { bubbles: true }))
  })
}

const path = () => [...document.querySelectorAll('[data-slot="crumbs"] li')].map((one) => one.textContent)
const confirm = (label: string) => {
  const button = control(label)
  return button instanceof HTMLButtonElement ? !button.disabled : false
}

test('where one is stands as a path, and the target is named and closed where the thing already lies', async () => {
  await open('move')

  expect(path()).toEqual(['My files', 'Project'])
  expect(confirm('Move to Project')).toBe(false)
  const labels = [...document.querySelectorAll('[role="dialog"] button')].map((one) => one.textContent)
  expect(labels.indexOf('Cancel')).toBeLessThan(labels.indexOf('Move to Project'))
})

const click = (on: Element, detail = 1) => act(async () => void on.dispatchEvent(new MouseEvent('click', { bubbles: true, detail })))
const marked = () => [...document.querySelectorAll('[aria-current="true"]')].map((one) => one.textContent)

test('one press marks a folder as the target, and confirming puts the thing into it', async () => {
  const seen = await open('move')

  await click(control('2026'))
  expect(marked()).toEqual(['2026'])
  expect(path()).toEqual(['My files', 'Project'])
  await press('Move to 2026')
  await settle()

  expect(seen.at(-1)?.data).toMatchObject({ action: 'move', parentId: YEAR.id })
})

test('a second press or the empty room takes the mark away', async () => {
  await open('move')

  await click(control('2026'))
  await click(control('2026'))
  expect(marked()).toEqual([])
  expect(confirm('Move to Project')).toBe(false)

  await click(control('2026'))
  await click(document.querySelector('[data-slot="folder-room"]') ?? document.body)
  expect(marked()).toEqual([])
})

test('a marked folder one may not write to closes the button and says why', async () => {
  closedToMe = [YEAR.id]
  await open('move')

  await click(control('2026'))

  expect(confirm('Move to 2026')).toBe(false)
  expect(document.querySelector('[data-slot="dialog-reason"]')).toBeTruthy()
})

test('a folder opened by two presses or the arrow becomes the target', async () => {
  const seen = await open('move')
  const row = () => control('2026')

  await click(row())
  await click(row(), 2)
  await settle()
  expect(path()).toEqual(['My files', 'Project', '2026'])

  await press('Move to 2026')
  await settle()
  expect(seen.at(-1)?.url).toMatch(/\/files\/actions$/)
  expect(seen.at(-1)?.data).toMatchObject({ action: 'move', parentId: YEAR.id })
})

test('a folder cannot be moved into itself', async () => {
  await open('move', [entry(OLD.id, OLD.name, true)])

  expect(control('Old').hasAttribute('disabled')).toBe(true)
  expect(() => control('Open Old')).toThrow()
  expect(control('Open 2026')).toBeTruthy()
})

test('a copy may stay in its own folder', async () => {
  await open('copy')

  expect(confirm('Copy to Project')).toBe(true)
})

test.each([['Invoices'], ['Invoices (1)']])('a new folder is made where one stands and opened as %s', async (stored) => {
  renamed = stored
  await open('move')

  await press('New folder')
  await typeName('Invoices')
  await press('Save')
  await settle()
  await settle()

  expect(path()).toEqual(['My files', 'Project', stored])
  expect(confirm(`Move to ${stored}`)).toBe(true)
})
