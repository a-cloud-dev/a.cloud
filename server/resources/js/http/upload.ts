import type { FileEntry } from '@/types/api'
import { noticeSignOut } from './signedOut'
import { withQuery } from './url'

export type UploadTarget = {
  parentId: number
  name: string
  modifiedAt: number
  onConflict: 'rename' | 'replace' | undefined
}

export type UploadHooks = {
  signal: AbortSignal
  onProgress: (loaded: number) => void
}

export class UploadFailure extends Error {
  readonly status: number
  readonly code: string

  constructor(status: number, code: string, message: string) {
    super(message)
    this.status = status
    this.code = code
  }
}

function readCookie(name: string): string | null {
  const match = document.cookie.split('; ').find((part) => part.startsWith(`${name}=`))
  return match ? decodeURIComponent(match.slice(name.length + 1)) : null
}

function failureOf(request: XMLHttpRequest): UploadFailure {
  noticeSignOut(request.status)
  try {
    const body: { code?: string; message?: string } = JSON.parse(request.responseText)
    return new UploadFailure(request.status, body.code ?? 'http_error', body.message ?? request.statusText)
  } catch {
    return new UploadFailure(request.status, 'http_error', request.statusText || `HTTP ${request.status}`)
  }
}

export function sendFile(file: File, target: UploadTarget, hooks: UploadHooks): Promise<FileEntry> {
  return new Promise((resolve, reject) => {
    if (hooks.signal.aborted) {
      reject(new DOMException('aborted', 'AbortError'))
      return
    }
    const request = new XMLHttpRequest()
    request.open('PUT', withQuery('/files', target))
    const token = readCookie('XSRF-TOKEN')
    if (token) request.setRequestHeader('X-XSRF-TOKEN', token)
    request.setRequestHeader('Content-Type', file.type || 'application/octet-stream')
    request.setRequestHeader('Accept', 'application/json')
    request.upload.onprogress = (event) => hooks.onProgress(event.loaded)
    request.onload = () => {
      if (request.status >= 200 && request.status < 300) {
        const entry: FileEntry = JSON.parse(request.responseText)
        resolve(entry)
        return
      }
      reject(failureOf(request))
    }
    request.onerror = () => reject(new UploadFailure(0, 'network', 'Network error'))
    request.onabort = () => reject(new DOMException('aborted', 'AbortError'))
    hooks.signal.addEventListener('abort', () => request.abort(), { once: true })
    request.send(file)
  })
}
