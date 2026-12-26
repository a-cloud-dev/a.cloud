import { act } from 'react'
import { createInertiaApp, router, usePage } from '@inertiajs/react'
import { beforeEach, expect, test, vi } from 'vitest'
import { onceLoaded } from './pageComponents'

const answers: (() => void)[] = []
const answer = { status: 200, headers: { 'x-inertia': 'true' }, data: JSON.stringify({ component: 'Files', url: '/files', version: null, props: { errors: {}, badges: 7 }, sharedProps: [] }) }
const Files = () => <p>{usePage().url} with {String(usePage().props.badges)}</p>
const load = vi.fn(async (_name: string) => {
  await new Promise((done) => setTimeout(done, 5))
  return Files
})

const settled = () => act(() => new Promise((done) => setTimeout(done, 60)))

beforeEach(async () => {
  load.mockClear()
  document.body.innerHTML = '<div id="app"></div>'
  history.replaceState(null, '', '/files')
  await createInertiaApp({
    progress: false,
    page: { component: 'Files', url: '/files', version: null, props: { errors: {}, badges: 1 }, flash: {}, rescuedProps: [], rememberedState: {} },
    http: { request: () => new Promise((done) => answers.push(() => done(answer))) },
    resolve: onceLoaded(load),
  })
  await settled()
})

test.each(['push', 'replace'] as const)('a file opened at the moment an answer arrives stays open: %s', async (how) => {
  router.reload({ only: ['badges'] })
  await settled()
  router[how]({ url: '/files?open=4', preserveState: true })
  answers.splice(0).forEach((arrive) => arrive())
  await settled()

  expect(document.body.textContent).toBe('/files?open=4 with 7')
  expect(load).toHaveBeenCalledTimes(1)
})
