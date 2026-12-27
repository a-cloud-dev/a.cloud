import { router } from '@inertiajs/react'
import type { FileEntry, Openers, UnopenedFile } from '@/types/api'
import { tNow } from '@/i18n'
import { notifyError } from '@/ui/dom/snackbar'
import { createStore } from '@/store'
import { choose } from './match'

export const openWith = createStore<{ entry: FileEntry } | null>(null)

const failed = () => notifyError(tNow('error.generic'))

function refused({ status }: { status: number }): boolean {
  if (status === 401) return true
  failed()
  return false
}

export function launch(fileId: number, app: string, always = false): void {
  router.post(`/files/${fileId}/open`, { app, always }, { onError: failed, onHttpException: refused })
}

export function openAsked({ app, file, address }: UnopenedFile): void {
  router.post(`/files/${file}/open`, { app, always: false, address }, { replace: true, onError: failed, onHttpException: refused })
}

export function createFile(folderId: number, app: string, extension: string, name: string): void {
  router.post(`/files/${folderId}/new`, { app, extension, name }, { onError: failed, onHttpException: refused })
}

export function openByApp(openers: Openers | undefined, entry: FileEntry): boolean {
  const choice = choose(openers, entry)
  if (choice.kind === 'none') return false
  if (choice.kind === 'app') launch(entry.id, choice.app.id)
  else openWith.set({ entry })
  return true
}
