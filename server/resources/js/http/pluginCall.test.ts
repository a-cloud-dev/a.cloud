import { http } from '@inertiajs/react'
import { afterAll, describe, expect, test } from 'vitest'
import { callPlugin } from './pluginCall'

const before = http.getClient()

afterAll(() => http.setClient(before))

const refusedWith = (status: number, body: unknown) => {
  http.setClient({ request: () => Promise.reject({ response: { status, data: typeof body === 'string' ? body : JSON.stringify(body) } }) })
  return callPlugin({ method: 'post', url: '/apps/notes/pages', data: {}, headers: {} })
}

describe('a refused call', () => {
  test('hands the reason for one field to the page', async () => {
    const answer = await refusedWith(422, { code: 'invalid', message: 'Too long.', field: 'title' })

    expect(answer).toEqual({ value: undefined, errors: { title: 'Too long.' } })
  })

  test('hands a reason without a field over as the one of the call, as for a conflict', async () => {
    const answer = await refusedWith(422, { code: 'invalid', message: 'Needed first: Due date.', field: '' })

    expect(answer.errors).toEqual({ call: 'Needed first: Due date.' })
  })

  test('says only that it was invalid when no reason came', async () => {
    expect((await refusedWith(422, '')).errors).toEqual({ call: 'invalid' })
    expect((await refusedWith(422, { code: 'invalid', field: 'title' })).errors).toEqual({ call: 'invalid' })
  })

  test.each([403, 404, 409, 429, 500, 503])('keeps what the server says about %i from the page', async (status) => {
    const answer = await refusedWith(status, { code: 'internal', message: 'relation "cards" does not exist', field: null })

    expect(answer.errors).toEqual({ call: `failed ${status}` })
  })
})
