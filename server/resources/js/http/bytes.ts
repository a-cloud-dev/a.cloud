import { http } from '@inertiajs/react'
import { noticeSignOut } from './signedOut'

export class BytesFailure extends Error {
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

export async function putBytes(url: string, body: Blob): Promise<string> {
  try {
    const response = await http.getClient().request({ method: 'put', url, data: body, headers: { Accept: 'application/json', 'Content-Type': 'application/octet-stream' } })
    return response.data
  } catch (cause) {
    const status = typeof cause === 'object' && cause !== null && 'response' in cause && typeof cause.response === 'object' && cause.response !== null && 'status' in cause.response && typeof cause.response.status === 'number' ? cause.response.status : 0
    noticeSignOut(status)
    throw new BytesFailure(status)
  }
}
