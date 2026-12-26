import type { MessageKey } from '@/i18n'
import { triggerDownload } from './download'

export function archiveProblem(status: number): MessageKey {
  if (status === 422) return 'files.archive.tooMuch'
  if (status === 403) return 'error.forbidden'
  return status === 404 ? 'error.code.not_found' : 'error.generic'
}

export async function downloadArchive(ids: readonly number[]): Promise<MessageKey | null> {
  const url = `/files/archive?ids=${ids.join(',')}`
  const answer = await fetch(url, { method: 'HEAD', credentials: 'same-origin', headers: { Accept: 'application/json' } }).catch(() => null)
  if (!answer) return 'error.network'
  if (!answer.ok) return archiveProblem(answer.status)
  triggerDownload(url)
  return null
}
