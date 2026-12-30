import { router } from '@inertiajs/react'
import { act } from 'react'
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest'
import type { FileEntry } from '@/types/api'
import { httpApi, HttpFailure } from '@/http/client'
import { later } from '@/ui/timers'
import { cleanup, click, draw } from './testing.dom.tsx'

vi.mock('@inertiajs/react', async (original) => ({ ...(await original<typeof import('@inertiajs/react')>()), usePage: () => ({ props: { me: { id: 1 } } }) }))

const file: FileEntry = {
  id: 42,
  name: 'Plan.txt',
  isDir: false,
  size: 3,
  mime: 'text/plain',
  etag: 'e',
  modifiedAt: 0,
  createdAt: 0,
  trashedAt: null,
  owner: { id: 1, username: 'mira', displayName: 'Mira' },
  modifiedBy: null,
  canEdit: true,
  canDelete: true,
  canShare: true,
  isMount: false,
  isStarred: false,
  isShared: false,
  hasThumbnail: false,
  place: null,
}

const all = { node: '42', actions: ['share', 'versions', 'rename', 'download'] }
const wait = async () => {
  for (let round = 0; round < 4; round += 1) await act(async () => new Promise<void>((resolve) => later(resolve, 20)))
}

const gone = new HttpFailure(404, 'not_found', 'Not found')
const trigger = (container: Element) => [...container.querySelectorAll('button')].find((button) => button.textContent === 'File actions')
const offered = () => [...document.querySelectorAll('[role="menuitem"]')].map((item) => item.textContent)
const item = (name: string) => [...document.querySelectorAll('[role="menuitem"]')].find((entry) => entry.textContent === name)
const open = async (container: Element) => {
  const button = trigger(container)
  if (!button) throw new Error('no menu')
  await act(async () => {
    button.focus()
    button.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }))
  })
  await wait()
}

let answer: () => Promise<FileEntry>

beforeEach(() => {
  answer = async () => file
  vi.spyOn(httpApi, 'givenFile').mockImplementation(() => answer())
})

afterEach(() => {
  cleanup()
  vi.restoreAllMocks()
  document.body.replaceChildren()
})

describe('the actions of a file an app shows', () => {
  test('is one button when only sharing is wanted, and nothing for whoever may not', async () => {
    const only = { node: '42', only: 'share' }
    const { container } = await draw([[2, 'FileActions', only, [], []]])
    await wait()
    const buttons = () => [...container.querySelectorAll('button')].map((button) => [button.textContent, button.getAttribute('aria-haspopup')])
    expect(buttons()).toEqual([['Share', null]])
    cleanup()
    answer = async () => ({ ...file, canShare: false })
    const refused = await draw([[2, 'FileActions', only, [], []]])
    await wait()
    expect(refused.container.querySelectorAll('button')).toHaveLength(0)
  })

  test('are those the person has on a file the app was given', async () => {
    const { container, sent } = await draw([[2, 'FileActions', all, [], []]])
    await wait()
    await open(container)

    expect(offered()).toEqual(['Share', 'Versions', 'Rename', 'Download'])
    expect(sent).toEqual([])
  })

  test('leave out what a person who may only read cannot do', async () => {
    answer = async () => ({ ...file, canEdit: false, canShare: false })
    const { container } = await draw([[2, 'FileActions', all, [], []]])
    await wait()
    await open(container)

    expect(offered()).toEqual(['Versions', 'Download'])
  })

  test('are not there for a file the app was never given', async () => {
    answer = async () => Promise.reject(gone)
    const { container } = await draw([[2, 'FileActions', all, [], []]])
    await wait()

    expect(container.querySelector('button')).toBeNull()
  })

  test('do nothing with a file taken away while the menu is open', async () => {
    const renamed = vi.spyOn(httpApi, 'renameGivenFile')
    const { container, sent } = await draw([[2, 'FileActions', all, [], []]])
    await wait()
    await open(container)
    answer = async () => Promise.reject(gone)
    await click(item('Rename'))
    await wait()

    expect(document.querySelector('input')).toBeNull()
    expect(renamed).not.toHaveBeenCalled()
    expect(trigger(container)).toBeUndefined()
    expect(sent).toEqual([])
  })

  test('rename through the shell, and the app hears nothing', async () => {
    const renamed = vi.spyOn(httpApi, 'renameGivenFile').mockResolvedValue()
    const { container, sent } = await draw([[2, 'FileActions', all, [], []]])
    await wait()
    await open(container)
    await click(item('Rename'))
    await wait()
    const input = document.querySelector('input')
    if (!input) throw new Error('no name field')
    await act(async () => {
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(input, 'Plan 2.txt')
      input.dispatchEvent(new Event('input', { bubbles: true }))
    })
    await act(async () => void input.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true })))
    await wait()

    expect(renamed).toHaveBeenCalledWith('notes', 42, 'Plan 2.txt')
    expect(document.querySelector('input')).toBeNull()
    expect(sent).toEqual([])
  })

  test('put a file into the trash only after the person said so by its name', async () => {
    const posted = vi.spyOn(router, 'visit').mockImplementation(() => undefined)
    const { container } = await draw([[2, 'FileActions', { node: '42', actions: ['trash'] }, [], []]])
    await wait()
    await open(container)
    await act(async () => void item('Move to trash')?.dispatchEvent(new MouseEvent('click', { bubbles: true })))
    await wait()

    expect(document.body.textContent).toContain('“Plan.txt”')
    expect(posted).not.toHaveBeenCalled()
    await act(async () => new Promise<void>((resolve) => later(resolve, 800)))
    const confirm = [...document.querySelectorAll<HTMLButtonElement>('[role="dialog"] button')].find((button) => button.textContent === 'Move to trash')
    await act(async () => confirm?.click())

    expect(posted).toHaveBeenCalledWith('/files/actions', expect.objectContaining({ method: 'post', data: { action: 'trash', ids: [42] } }))
  })

  test('offer no trash to a person who may not delete the file', async () => {
    answer = async () => ({ ...file, canDelete: false })
    const { container } = await draw([[2, 'FileActions', { node: '42', actions: ['trash'] }, [], []]])
    await wait()

    expect(trigger(container)).toBeUndefined()
  })

  test.each([
    [{ kind: 'folder', id: 7, name: 'Invoices' }, '“Invoices”'],
    [{ kind: 'team', id: 3, name: 'Marketing' }, '“Marketing”'],
    [{ kind: 'root', id: null, name: '' }, '“My files”'],
    [{ kind: 'shared', id: null, name: '' }, '“Shared with me”'],
  ] as const)('name the folder of the file in the trash question, for %j', async (place, named) => {
    answer = async () => ({ ...file, place })
    const { container } = await draw([[2, 'FileActions', { node: '42', actions: ['trash'] }, [], []]])
    await wait()
    await open(container)
    await act(async () => void item('Move to trash')?.dispatchEvent(new MouseEvent('click', { bubbles: true })))
    await wait()

    expect(document.querySelector('[role="dialog"]')?.textContent).toContain(named)
  })

  test.each([
    [{ kind: 'folder', id: 7, name: 'Invoices' }, 'from “Invoices”, shared by Ben,'],
    [{ kind: 'shared', id: null, name: '' }, 'from “Shared with me”, shared by Ben,'],
  ] as const)('say who shared a file of another person, in %j', async (place, said) => {
    answer = async () => ({ ...file, place, owner: { id: 9, username: 'ben', displayName: 'Ben' } })
    const { container } = await draw([[2, 'FileActions', { node: '42', actions: ['trash'] }, [], []]])
    await wait()
    await open(container)
    await act(async () => void item('Move to trash')?.dispatchEvent(new MouseEvent('click', { bubbles: true })))
    await wait()

    expect(document.querySelector('[role="dialog"]')?.textContent).toContain(said)
  })
})
