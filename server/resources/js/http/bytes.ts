import { noticeSignOut } from './signedOut'

class BytesFailure extends Error {
  constructor(readonly status: number) {
    super(`HTTP ${status}`)
  }
}

const REFUSED_BY_STATUS = { Accept: 'application/json' }

export async function statusOf(url: string): Promise<number> {
  try {
    const { status } = await fetch(url, { credentials: 'same-origin', cache: 'no-store', redirect: 'manual', headers: REFUSED_BY_STATUS })
    noticeSignOut(status)
    return status
  } catch {
    return 0
  }
}

export async function getBytes(url: string): Promise<Uint8Array> {
  const response = await fetch(url, { credentials: 'same-origin', headers: REFUSED_BY_STATUS })
  noticeSignOut(response.status)
  if (!response.ok) throw new BytesFailure(response.status)
  return new Uint8Array(await response.arrayBuffer())
}

const NOT_DRAWN: ReadonlySet<number> = new Set([404, 415])

async function answered(url: string, method: 'GET' | 'HEAD'): Promise<Response | null> {
  const response = await fetch(url, { method, credentials: 'same-origin', headers: REFUSED_BY_STATUS })
  noticeSignOut(response.status)
  if (response.ok) return response
  if (method === 'GET' && NOT_DRAWN.has(response.status)) return null
  throw new BytesFailure(response.status)
}

export async function versionOf(url: string): Promise<string> {
  const response = await answered(url, 'HEAD')
  return (response?.headers.get('ETag') ?? '').replace(/^W\//, '').replaceAll('"', '')
}

export async function getPicture(url: string): Promise<Blob | null> {
  const response = await answered(url, 'GET')
  return response === null ? null : response.blob()
}
