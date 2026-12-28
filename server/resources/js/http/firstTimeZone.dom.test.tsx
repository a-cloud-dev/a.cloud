import { router } from '@inertiajs/react'
import { beforeEach, expect, test, vi } from 'vitest'
import { answerWith, startPage } from '@/test-page'
import { tellFirstTimeZone } from './firstTimeZone'

const reload = vi.spyOn(router, 'reload').mockImplementation(() => undefined)

beforeEach(() => {
  startPage()
  sessionStorage.clear()
  reload.mockClear()
})

test('the zone of this browser is told once, and the page then has it', async () => {
  const seen = answerWith(() => ({ status: 204, data: '' }))
  await Promise.all([tellFirstTimeZone('7'), tellFirstTimeZone('7')])
  const { timeZone } = Intl.DateTimeFormat().resolvedOptions()
  expect(seen).toMatchObject([{ method: 'put', url: '/account/time-zone', data: { timeZone } }])
  expect(reload).toHaveBeenCalledExactlyOnceWith({ only: ['me', 'profile'] })
})

test('a refused zone is not told again in this session', async () => {
  const seen = answerWith(() => ({ status: 422, data: '{}' }))
  await tellFirstTimeZone('7')
  await tellFirstTimeZone('7')
  expect(seen).toHaveLength(1)
  expect(reload).not.toHaveBeenCalled()
})
