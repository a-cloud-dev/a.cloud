import { http } from '@inertiajs/react'
import type { Errors, Json, Method } from '@a-cloud/ui/protocol'
import { noticeSignOut } from './signedOut'
import { withQuery } from './url'
import { sendBinary } from './xsrf'

export type CallAnswer = { value: Json | undefined; errors: Errors }

export type CallRequest = { method: Method; url: string; data: Record<string, Json> | undefined; headers: Record<string, string> }

const UNPROCESSABLE = 422

const isRecord = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null

type Body = { data?: Json; message?: unknown; field?: unknown }

const parsed = (text: unknown): Body => {
  if (typeof text !== 'string' || text === '') return {}
  const value: Body | null = JSON.parse(text)
  return value ?? {}
}

function failures(cause: unknown): Errors {
  const response = isRecord(cause) && isRecord(cause.response) ? cause.response : {}
  noticeSignOut(Number(response.status ?? 0))
  if (response.status !== UNPROCESSABLE) return { call: `failed ${String(response.status ?? 0)}` }
  const { message, field } = parsed(response.data)
  if (typeof message !== 'string' || message === '') return { call: 'invalid' }
  return { [typeof field === 'string' && field !== '' ? field : 'call']: message }
}

export async function callPlugin({ method, url, data, headers }: CallRequest): Promise<CallAnswer> {
  const query = method === 'get' && data ? Object.fromEntries(Object.entries(data).map(([name, value]) => [name, String(value)])) : undefined
  try {
    const response = await http.getClient().request({
      method,
      url: withQuery(url, query),
      data: method === 'get' ? undefined : data,
      headers: { ...headers, Accept: 'application/json', 'X-Plugin-Call': '1' },
    })
    return { value: parsed(response.data).data, errors: {} }
  } catch (cause) {
    return { value: undefined, errors: failures(cause) }
  }
}

export async function uploadForPlugin(plugin: string, file: File, onProgress: (percent: number) => void): Promise<string> {
  const answer = await sendBinary<{ id?: unknown }>(withQuery(`/apps/${plugin}/uploads`, { name: file.name }), file, onProgress)
  if (typeof answer.id !== 'string') throw new Error('the upload has no id')
  return answer.id
}
