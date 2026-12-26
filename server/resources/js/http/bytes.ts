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
