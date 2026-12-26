import { useSyncExternalStore } from 'react'
import { router } from '@inertiajs/react'
import { UploadFailure, sendFile } from '@/http/upload'
import { UploadRunner, type SendOptions } from './runner'
import type { UploadItem } from './queueState'
import { ensureFolder } from './folders'

function send(file: File, parentId: number, options: SendOptions) {
  return sendFile(file, { parentId, name: file.name, modifiedAt: Math.floor(file.lastModified / 1000), onConflict: options.onConflict }, options)
}

export const uploads = new UploadRunner({
  send,
  ensureFolder,
  isConflict: (failure) => failure instanceof UploadFailure && failure.status === 409,
  messageOf: (failure) => {
    if (failure instanceof UploadFailure && failure.status === 502) return { key: 'upload.notStored' }
    return failure instanceof Error ? failure.message : String(failure)
  },
  isAbort: (failure) => failure instanceof DOMException && failure.name === 'AbortError',
})

export const REFRESH = { only: ['folder', 'crumbs', 'entries', 'me'], reset: ['entries'] }

uploads.onFinished(() => {
  router.flushAll()
  router.reload({ ...REFRESH, async: true })
})

export function useUploads(): readonly UploadItem[] {
  return useSyncExternalStore(uploads.subscribe, uploads.getSnapshot, uploads.getSnapshot)
}
