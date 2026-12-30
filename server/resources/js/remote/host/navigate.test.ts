import { expect, test, vi } from 'vitest'
import { navigate } from './navigate.ts'

type Visit = { only: string[]; onSuccess: (page: { props: object }) => void; onError: (errors: Record<string, string>) => void; onNetworkError: () => void; onHttpException: (response: { status: number }) => void; onFinish: () => void }

const server = vi.hoisted(() => ({ answer: (_: Visit): void => undefined }))

vi.mock('@inertiajs/react', () => ({
  router: {
    visit: (_: string, visit: Visit) => {
      server.answer(visit)
      visit.onFinish()
    },
  },
}))

const change = { t: 'visit', i: 1, id: 1, method: 'post', path: '/notes', data: { text: 'Pier 4' } } as const

const answeredBy = (answer: (visit: Visit) => void) => void (server.answer = answer)

test('a change that was taken has no errors', async () => {
  answeredBy(() => undefined)

  expect(await navigate('/apps/notes/notes', change, {})).toEqual({})
})

test('a change that was refused has the words of the app', async () => {
  answeredBy(({ onError }) => onError({ text: 'Too long' }))

  expect(await navigate('/apps/notes/notes', change, {})).toEqual({ text: 'Too long' })
})

test('an app cannot tell a file the person is asked about from one that does not exist', async () => {
  answeredBy(({ onSuccess }) => onSuccess({ props: { unopened: { file: 7 } } }))
  const asked = await navigate('/apps/notes/open/7', change, {})
  answeredBy(({ onHttpException }) => onHttpException({ status: 404 }))

  expect(asked).toEqual(await navigate('/apps/notes/open/8', change, {}))
})

test('a change that never reached the server is told to the app as failed', async () => {
  answeredBy(({ onNetworkError }) => onNetworkError())

  expect(await navigate('/apps/notes/notes', change, {})).toEqual({ visit: 'failed 0' })
})

test('a file is asked for once, when the visit begins, and given what the page that answers has', async () => {
  const given: (string | undefined)[] = []
  const asked = vi.fn(() => (address: string | undefined) => {
    given.push(address)
    return {}
  })
  answeredBy(({ onSuccess }) => onSuccess({ props: { files: { export: '/apps/notes/drive/3' } } }))

  expect(await navigate('/apps/notes/export', { ...change, download: 'export' }, {}, asked)).toEqual({})
  expect([given, asked.mock.calls.length]).toEqual([['/apps/notes/drive/3'], 1])

  answeredBy(({ onHttpException }) => onHttpException({ status: 500 }))
  expect(await navigate('/apps/notes/export', { ...change, download: 'export' }, {}, asked)).toEqual({ visit: 'failed 500' })
})

test('an answer that brings only a part brings the file that was asked for', async () => {
  const told: string[][] = []
  answeredBy(({ only }) => void told.push(only))

  await navigate('/apps/notes/export', { ...change, only: ['notes'], download: 'export' }, {})
  await navigate('/apps/notes/notes', { ...change, only: ['notes'] }, {})

  expect(told).toEqual([['data.notes', 'errors', 'files'], ['data.notes', 'errors']])
})

test.each([403, 500, 503])('an answer of %i is told to the app as failed', async (status) => {
  answeredBy(({ onHttpException }) => onHttpException({ status }))

  expect(await navigate('/apps/notes/notes', change, {})).toEqual({ visit: `failed ${status}` })
})
