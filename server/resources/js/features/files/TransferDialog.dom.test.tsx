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

function view(id: number): FolderView {
  const crumbs = id === ROOT.id ? [ROOT] : id === PROJECT.id ? [ROOT, PROJECT] : id === YEAR.id ? [ROOT, PROJECT, YEAR] : [ROOT, PROJECT, { id, name: created[id - 100] ?? '' }]
  const inside = id === ROOT.id ? [PROJECT] : id === PROJECT.id ? [YEAR, OLD, ...created.map((name, index) => ({ id: 100 + index, name }))] : []
  return { folder: entry(id, crumbs.at(-1)?.name ?? '', true), crumbs, entries: inside.map((one) => entry(one.id, one.name, true)), total: inside.length, next: null }
}

beforeEach(() => {
  startPage()
  created = []
})

async function open(mode: TransferMode, entries: FileEntry[] = [entry(9, 'notes.txt')]) {
  const seen = answerWith((request) => {
    const folder = /\/files\/folders\/(\d+)\/children/.exec(request.url)
    if (folder) return { status: 200, data: JSON.stringify(view(Number(folder[1]))) }
    if (request.url.endsWith('/files/folders')) created = [...created, JSON.parse(JSON.stringify(request.data)).name]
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

test('one press chooses a folder, a second or the arrow opens it, and it becomes the target', async () => {
  const seen = await open('move')
  const row = () => control('2026')

  await act(async () => void row().dispatchEvent(new MouseEvent('click', { bubbles: true, detail: 1 })))
  expect(row().getAttribute('aria-current')).toBe('true')
  expect(path()).toEqual(['My files', 'Project'])

  await act(async () => void row().dispatchEvent(new MouseEvent('click', { bubbles: true, detail: 2 })))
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

test('a new folder is made where one stands and opened', async () => {
  await open('move')

  await press('New folder')
  await typeName('Invoices')
  await press('Save')
  await settle()
  await settle()

  expect(path()).toEqual(['My files', 'Project', 'Invoices'])
  expect(confirm('Move to Invoices')).toBe(true)
})
