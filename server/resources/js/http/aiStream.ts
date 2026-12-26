import type { AiChatRequest, AiStreamEvent } from '@/types/api'
import { noticeSignOut } from './signedOut'

function readXsrfToken(): string | null {
  const match = document.cookie
    .split('; ')
    .find((entry) => entry.startsWith('XSRF-TOKEN='))
  if (!match) return null
  try {
    return decodeURIComponent(match.slice('XSRF-TOKEN='.length))
  } catch {
    return null
  }
}

function isStreamEvent(value: unknown): value is AiStreamEvent {
  return typeof value === 'object' && value !== null && 'event' in value
}

export async function streamAiChat(
  body: AiChatRequest,
  onEvent: (event: AiStreamEvent) => void,
  signal?: AbortSignal,
): Promise<boolean> {
  const headers: Record<string, string> = {
    'Content-Type': 'application/json',
    Accept: 'application/json, text/event-stream',
  }
  const token = readXsrfToken()
  if (token) headers['X-XSRF-TOKEN'] = token

  const response = await fetch('/ai/chat/stream', {
    method: 'POST',
    headers,
    body: JSON.stringify(body),
    credentials: 'same-origin',
    signal,
  })
  noticeSignOut(response.status)
  if (!response.ok || !response.body) return false

  const reader = response.body.getReader()
  const decoder = new TextDecoder()
  let buffer = ''

  while (true) {
    const chunk = await reader.read()
    if (chunk.done) break
    buffer += decoder.decode(chunk.value, { stream: true })
    const frames = buffer.split('\n\n')
    buffer = frames.pop() ?? ''
    for (const frame of frames) {
      const dataLines = frame
        .split('\n')
        .filter((line) => line.startsWith('data:'))
        .map((line) => line.slice(5).trim())
      if (dataLines.length === 0) continue
      const raw = dataLines.join('\n')
      try {
        const parsed: unknown = JSON.parse(raw)
        if (isStreamEvent(parsed)) onEvent(parsed)
      } catch {
        continue
      }
    }
  }
  return true
}
