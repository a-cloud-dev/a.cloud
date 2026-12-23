import { router } from '@inertiajs/react'
import type { FileEntry, Openers } from '@/types/api'
import { tNow } from '@/i18n'
import { notifyError } from '@/ui/hooks/snackbar'
import { requestChannel } from '@/ui/hooks/request'
import { choose } from './match'

export const openWith = requestChannel<{ entry: FileEntry }>()

const failed = () => notifyError(tNow('error.generic'))

function refused(): false {
  failed()
  return false
}

export function launch(fileId: number, app: string, always = false): void {
  router.post(`/files/${fileId}/open`, { app, always }, { onError: failed, onHttpException: refused })
}

export function createFile(folderId: number, app: string, extension: string, name: string): void {
  router.post(`/files/${folderId}/new`, { app, extension, name }, { onError: failed, onHttpException: refused })
}

export function openByApp(openers: Openers | undefined, entry: FileEntry): boolean {
  const choice = choose(openers, entry)
  if (choice.kind === 'none') return false
  if (choice.kind === 'app') launch(entry.id, choice.app.id)
  else openWith.ask({ entry })
  return true
}
