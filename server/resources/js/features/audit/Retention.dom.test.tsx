import { router } from '@inertiajs/react'
import { act } from 'react'
import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import { draw, field, startPage, type } from '@/test-page'
import { Retention } from './Retention'

const leaveField = () => act(async () => void field('Days to keep entries (0 keeps everything)').dispatchEvent(new FocusEvent('focusout', { bubbles: true })))

beforeEach(startPage)
afterEach(() => void vi.restoreAllMocks())

test('leaving the field as it was sends nothing, so nobody is asked to confirm', async () => {
  const put = vi.spyOn(router, 'put').mockImplementation(() => {})
  await draw(<Retention days={365} />)

  await leaveField()

  expect(put).not.toHaveBeenCalled()
})

test('another number is sent', async () => {
  const put = vi.spyOn(router, 'put').mockImplementation(() => {})
  await draw(<Retention days={365} />)
  await type('Days to keep entries (0 keeps everything)', '30')

  await leaveField()

  expect(put).toHaveBeenCalledWith('/admin/audit/settings', { retentionDays: 30 }, { preserveScroll: true })
})
