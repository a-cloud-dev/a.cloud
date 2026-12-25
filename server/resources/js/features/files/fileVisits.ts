import { router } from '@inertiajs/react'
import type { Errors, Page } from '@inertiajs/core'
import type { FileEntry } from '@/types/api'
import { tNow, tNowPlural } from '@/i18n'
import { notify, notifyError } from '@/ui/hooks/snackbar'
import { idSet, patchEntries, type EntryUpdate } from './propsPatch'

const AROUND = ['folder', 'crumbs', 'me']
const RELOAD = [...AROUND, 'entries']
const FIRST_PAGE = 1

type Verb = 'post' | 'put' | 'delete'

type Step = {
  method: Verb
  url: string
  data?: Record<string, string | number | boolean>
  update?: EntryUpdate
  ids: ReadonlySet<number>
  quiet?: boolean
  bringsBack?: boolean
}

function firstError(errors: Errors): string {
  const first = Object.values(errors)[0]
  return typeof first === 'string' ? first : tNow('error.generic')
}

let isPastFirstPage = false

function notePage(page: Page): void {
  const shown = page.scrollProps?.entries?.currentPage ?? FIRST_PAGE
  isPastFirstPage = shown !== FIRST_PAGE
}

router.on('success', (event) => notePage(event.detail.page))
router.on('navigate', (event) => notePage(event.detail.page))

function visitStep(step: Step, onSuccess: () => void, onFailure: (problem: string) => void): void {
  const { ids, update } = step
  const keepsRows = isPastFirstPage && update !== undefined && !step.bringsBack
  const fail = (problem: string) => {
    if (!step.quiet) notifyError(problem)
    onFailure(problem)
  }
  router.visit(step.url, {
    method: step.method,
    data: step.data,
    async: true,
    preserveScroll: true,
    preserveState: true,
    only: keepsRows ? AROUND : RELOAD,
    reset: keepsRows ? [] : ['entries'],
    optimistic: update ? (props) => patchEntries(props, ids, update) : undefined,
    onSuccess,
    onError: (errors) => fail(firstError(errors)),
    onHttpException: () => {
      fail(tNow('error.generic'))
      return false
    },
    onNetworkError: () => {
      fail(tNow('error.network'))
      return false
    },
  })
}

function runChain(steps: readonly Step[], onDone: () => void): void {
  const [first, ...rest] = steps
  if (!first) {
    onDone()
    return
  }
  visitStep(first, () => runChain(rest, onDone), () => undefined)
}

export function starEntries(entries: readonly FileEntry[], isStarred: boolean): void {
  const ids = idSet(entries)
  const update: EntryUpdate = (entry) => ({ ...entry, isStarred })
  const steps = entries.map((entry): Step => ({ method: 'put', url: `/files/${entry.id}/star`, data: { isStarred }, update, ids }))
  runChain(steps, () => (isStarred ? notify(tNowPlural('toast.starred', entries.length)) : undefined))
}

export function restoreEntries(entries: readonly FileEntry[]): void {
  const ids = idSet(entries)
  const steps = entries.map((entry): Step => ({ method: 'post', url: `/files/${entry.id}/restore`, update: () => null, ids, bringsBack: true }))
  runChain(steps, () => notify(tNowPlural('toast.restored', entries.length)))
}

export function trashEntries(entries: readonly FileEntry[]): void {
  const ids = idSet(entries)
  const steps = entries.map((entry): Step => ({ method: 'post', url: `/files/${entry.id}/trash`, update: () => null, ids }))
  runChain(steps, () =>
    notify(tNowPlural('toast.trashed', entries.length), {
      action: { label: tNow('common.undo'), run: () => restoreEntries(entries) },
    }),
  )
}

export function purgeEntries(entries: readonly FileEntry[]): void {
  const ids = idSet(entries)
  const steps = entries.map((entry): Step => ({ method: 'delete', url: `/files/${entry.id}`, update: () => null, ids }))
  runChain(steps, () => notify(tNowPlural('toast.purged', entries.length)))
}

export function emptyTrash(): void {
  visitStep(
    { method: 'delete', url: '/files/trash', ids: new Set() },
    () => notify(tNow('toast.trashEmptied')),
    () => undefined,
  )
}

export function renameEntry(entry: FileEntry, parentId: number, name: string, { undo = true, inline = false }: { undo?: boolean; inline?: boolean } = {}): Promise<string | null> {
  const step: Step = {
    method: 'post',
    url: `/files/${entry.id}/relocate`,
    data: { parentId, name },
    update: (current) => ({ ...current, name }),
    ids: idSet([entry]),
    quiet: inline,
  }
  return new Promise((resolve) => {
    visitStep(
      step,
      () => {
        if (undo) notify(tNow('toast.renamed'), { action: { label: tNow('common.undo'), run: () => void renameEntry({ ...entry, name }, parentId, entry.name, { undo: false }) } })
        resolve(null)
      },
      resolve,
    )
  })
}

export function moveEntries(entries: readonly FileEntry[], fromParent: number, toParent: number, folderName: string, withUndo = true): void {
  const ids = idSet(entries)
  const steps = entries.map(
    (entry): Step => ({ method: 'post', url: `/files/${entry.id}/relocate`, data: { parentId: toParent, name: entry.name }, update: () => null, ids, bringsBack: !withUndo }),
  )
  runChain(steps, () => {
    if (!withUndo) return
    notify(tNowPlural('toast.moved', entries.length, { folder: folderName }), {
      action: { label: tNow('common.undo'), run: () => moveEntries(entries, toParent, fromParent, '', false) },
    })
  })
}

export function copyEntries(entries: readonly FileEntry[], parentId: number, sameFolder: boolean): void {
  const steps = entries.map(
    (entry): Step => ({
      method: 'post',
      url: `/files/${entry.id}/copy`,
      data: { parentId, name: sameFolder ? tNow('files.copyName', { name: entry.name }) : entry.name },
      ids: new Set(),
    }),
  )
  runChain(steps, () => notify(tNowPlural('toast.copied', entries.length)))
}

export function createFolder(parentId: number, name: string): Promise<string | null> {
  return new Promise((resolve) => visitStep({ method: 'post', url: '/files/folders', data: { parentId, name }, ids: new Set(), quiet: true }, () => resolve(null), resolve))
}
