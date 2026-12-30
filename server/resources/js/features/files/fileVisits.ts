import { router } from '@inertiajs/react'
import type { Errors, Page, RequestPayload } from '@inertiajs/core'
import type { FileEntry, FilesAction, FilesActionRequest, TrashNotice } from '@/types/api'
import { currentTranslator, tNow, tNowPlural } from '@/i18n'
import { serverError } from '@/i18n/serverErrors'
import { notify, notifyError } from '@/ui/dom/snackbar'
import { isPastFirstPage } from './loadedPages'
import { idSet, patchEntries, type EntryUpdate } from './propsPatch'

const AROUND = ['folder', 'crumbs', 'me']
const RELOAD = [...AROUND, 'entries']

export type MoveTarget = { id: number; name: string; owner: number | undefined }

type Step = {
  method: 'post' | 'delete'
  url: string
  data?: RequestPayload
  update?: EntryUpdate
  ids: ReadonlySet<number>
  entries?: readonly FileEntry[]
  quiet?: boolean
  bringsBack?: boolean
}

const PER_FILE = 'files.'

function problemOf(errors: Errors, entries: readonly FileEntry[]): string {
  const refused = entries.filter((entry) => errors[`${PER_FILE}${entry.id}`])
  const [key, raw] = Object.entries(errors)[0] ?? []
  const reason = serverError(currentTranslator(), raw) ?? tNow('error.generic')
  if (!key?.startsWith(PER_FILE) || refused.length === 0) return reason
  return tNow('toast.refused', { names: refused.map((entry) => entry.name).join(', '), reason })
}

function visitStep(step: Step, onSuccess: (page?: Page) => void, onFailure: (problem: string) => void): void {
  const { ids, update } = step
  const keepsRows = isPastFirstPage() && update !== undefined && !step.bringsBack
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
    onError: (errors) => fail(problemOf(errors, step.entries ?? [])),
    onHttpException: ({ status }) => {
      if (status === 401) {
        onFailure(tNow('error.signedOut'))
        return true
      }
      fail(tNow('error.generic'))
      return false
    },
    onNetworkError: () => {
      fail(tNow('error.network'))
      return false
    },
  })
}

type Extra = Pick<FilesActionRequest, 'parentId' | 'names'>

function act(action: FilesAction, entries: readonly FileEntry[], onDone: (page?: Page) => void, extra: Partial<Extra> = {}, shown: Pick<Step, 'update' | 'bringsBack'> = {}): void {
  const data = { action, ids: entries.map((entry) => entry.id), ...extra }
  visitStep({ method: 'post', url: '/files/actions', data, entries, ids: idSet(entries), ...shown }, onDone, () => undefined)
}

export function starEntries(entries: readonly FileEntry[], isStarred: boolean): void {
  const update: EntryUpdate = (entry) => ({ ...entry, isStarred })
  act(isStarred ? 'star' : 'unstar', entries, () => (isStarred ? notify(tNowPlural('toast.starred', entries.length)) : undefined), {}, { update })
}

export function restoreEntries(entries: readonly FileEntry[]): void {
  act('restore', entries, () => notify(tNowPlural('toast.restored', entries.length)), {}, { update: () => null, bringsBack: true })
}

function notifyTrashed(entries: readonly FileEntry[], notice: TrashNotice | undefined): void {
  const count = entries.length
  if (notice?.restorable) notify(tNowPlural('toast.trashed', count), { action: { label: tNow('common.undo'), run: () => restoreEntries(entries) } })
  else if (notice?.owner) notify(tNowPlural('toast.trashedTo', count, { owner: notice.owner }))
  else notify(tNowPlural('toast.trashedToOwners', count))
}

export function trashEntries(entries: readonly FileEntry[]): void {
  act('trash', entries, (page) => notifyTrashed(entries, page?.flash.trashed), {}, { update: () => null })
}

export function purgeEntries(entries: readonly FileEntry[]): void {
  act('purge', entries, () => notify(tNowPlural('toast.purged', entries.length)), {}, { update: () => null })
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

export function moveEntries(entries: readonly FileEntry[], fromParent: number, to: MoveTarget, withUndo = true): void {
  const isUndoable = entries.every(({ owner }) => owner.id === to.owner)
  const done = () => {
    if (!withUndo) return
    notify(tNowPlural('toast.moved', entries.length, { folder: to.name }), {
      action: !isUndoable ? undefined : { label: tNow('common.undo'), run: () => moveEntries(entries, to.id, { ...to, id: fromParent }, false) },
    })
  }
  act('move', entries, done, { parentId: to.id }, { update: () => null, bringsBack: !withUndo })
}

export function copyEntries(entries: readonly FileEntry[], parentId: number, sameFolder: boolean): void {
  const names = sameFolder ? entries.map((entry) => tNow('files.copyName', { name: entry.name })) : undefined
  act('copy', entries, () => notify(tNowPlural('toast.copied', entries.length)), { parentId, names })
}

export function createFolder(parentId: number, name: string): Promise<string | null> {
  return new Promise((resolve) => visitStep({ method: 'post', url: '/files/folders', data: { parentId, name }, ids: new Set(), quiet: true }, () => resolve(null), resolve))
}
