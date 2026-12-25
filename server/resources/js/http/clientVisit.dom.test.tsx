import { router } from '@inertiajs/react'
import { expect, test, vi } from 'vitest'
import { answerWith } from '@/test-page'
import { changeUrl } from './clientVisit'

const PAGE = { component: 'Test', url: '/files', version: null, props: { errors: {} }, flash: {}, rememberedState: {}, rescuedProps: [] }

async function pageWithSlowFirstVisit(answered: string) {
  window.history.replaceState(null, '', '/files')
  const held: (() => void)[] = []
  const slow = { on: false }
  const resolveComponent = () => (slow.on ? new Promise<null>((resolve) => held.push(() => resolve(null))) : Promise.resolve(null))
  const swapComponent = vi.fn(async () => undefined)
  router.init({ initialPage: PAGE, resolveComponent, swapComponent })
  await vi.waitFor(() => expect(swapComponent).toHaveBeenCalled())
  answerWith(() => ({ status: 200, headers: { 'x-inertia': 'true' }, data: JSON.stringify({ ...PAGE, url: answered }) }))
  slow.on = true
  return { held, resolveTheRestAtOnce: () => void (slow.on = false) }
}

const finished = () => new Promise<void>((resolve) => void router.once('finish', () => resolve()))

test.each(['push', 'replace'] as const)('a %s of the address survives the answer of a reload that crosses it', async (how) => {
  const { held, resolveTheRestAtOnce } = await pageWithSlowFirstVisit('/files')

  changeUrl('/files?open=7', how)
  await vi.waitFor(() => expect(held).toHaveLength(1))
  const reloaded = finished()
  router.reload()
  await vi.waitFor(() => expect(held).toHaveLength(2))
  resolveTheRestAtOnce()
  held.forEach((release) => release())
  await reloaded

  await vi.waitFor(() => expect(window.location.search).toBe('?open=7'))
})

test('an address that was dropped for another page is not said again there', async () => {
  const { held, resolveTheRestAtOnce } = await pageWithSlowFirstVisit('/calendar')

  changeUrl('/files?open=7', 'push')
  await vi.waitFor(() => expect(held).toHaveLength(1))
  const visited = finished()
  router.visit('/calendar')
  await vi.waitFor(() => expect(held).toHaveLength(2))
  resolveTheRestAtOnce()
  held.forEach((release) => release())
  await visited
  await new Promise((resolve) => setTimeout(resolve, 50))

  expect(window.location.pathname + window.location.search).toBe('/calendar')
})
