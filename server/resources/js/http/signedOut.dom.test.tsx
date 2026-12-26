import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import { HttpResponseError } from '@inertiajs/core'
import { http } from '@inertiajs/react'
import { saysSignedOut } from '@/i18n/serverErrors'
import { call } from './client'
import { onSignedOut } from './signedOut'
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

test('an action sent after the sign-in ended tells the page, any other refusal does not', async () => {
  const told = vi.fn()
  const stop = onSignedOut(told)
  const refused = (status: number, code: string) => vi.fn(() => Promise.reject(new HttpResponseError(`HTTP ${status}`, { status, headers: {}, data: JSON.stringify({ code }) })))
  const client = vi.spyOn(http, 'getClient')

  client.mockReturnValue({ request: refused(422, 'invalid') })
  await expect(call('post', '/files/1/comments', { body: 'Hello' })).rejects.toMatchObject({ code: 'invalid' })
  expect(told).not.toHaveBeenCalled()

  client.mockReturnValue({ request: refused(401, 'unauthorized') })
  const failure: unknown = await call('post', '/files/1/comments', { body: 'Hello' }).catch((cause: unknown) => cause)
  expect(told).toHaveBeenCalledOnce()
  expect(saysSignedOut(failure)).toBe(true)
  stop()
  client.mockRestore()
})
