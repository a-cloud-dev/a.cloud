import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import { streamAiChat } from './aiStream'
import { loadText } from './text'

const context = { app: 'files', path: '/files', title: null, fileId: null, fileKind: null, threadId: null, pageId: null }

function answerAsAGuest(_url: string, init: RequestInit): Promise<Response> {
  const [preferred] = (new Headers(init.headers).get('accept') ?? '*/*').split(',')
  return Promise.resolve(preferred === 'application/json' ? new Response('{}', { status: 401 }) : new Response('the page of the sign-in'))
}

beforeEach(() => void vi.stubGlobal('fetch', vi.fn(answerAsAGuest)))
afterEach(() => void vi.unstubAllGlobals())

test('the preview of a text fails after the sign-in ended instead of showing the page of the sign-in', async () => {
  await expect(loadText('/files/1/content')).rejects.toThrow('HTTP 401')
})

test('the assistant does not take the page of the sign-in for an answer', async () => {
  expect(await streamAiChat({ messages: [], context }, () => undefined)).toBe(false)
})
