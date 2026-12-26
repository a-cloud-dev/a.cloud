import { noticeSignOut } from './signedOut'

const MAX_TEXT_BYTES = 512 * 1024

export async function loadText(url: string, signal?: AbortSignal): Promise<string> {
  const response = await fetch(url, {
    credentials: 'same-origin',
    signal,
    headers: { Accept: 'application/json', Range: `bytes=0-${MAX_TEXT_BYTES - 1}` },
  })
  noticeSignOut(response.status)
  if (!response.ok) throw new Error(`HTTP ${response.status}`)
  return response.text()
}
