import { act } from 'react'
import { afterEach, expect, test, vi } from 'vitest'
import { cancelConfirmation, finishConfirmation } from '@/http/confirmation'
import { answerWith, draw, press } from '@/test-page'
import * as leave from '@/ui/dom/leave'
import { ExportButton } from './ExportButton'

const settle = () => act(() => new Promise<void>((done) => setTimeout(done, 30)))

const session = (fresh: boolean) => answerWith(() => ({ status: 200, data: JSON.stringify({ password: true, code: false, passkey: false, fresh }) }))

afterEach(() => {
  cancelConfirmation()
  vi.restoreAllMocks()
})

test('a stale session confirms first and then loads the file once', async () => {
  session(false)
  const left = vi.spyOn(leave, 'leaveTo').mockImplementation(() => {})
  await draw(<ExportButton href="/admin/audit/export?q=x" />)
  await press('Export CSV')
  await settle()
  expect(left).not.toHaveBeenCalled()

  await act(async () => finishConfirmation())

  expect(left.mock.calls).toEqual([['/admin/audit/export?q=x']])
})

test('a fresh session loads the file at once', async () => {
  session(true)
  const left = vi.spyOn(leave, 'leaveTo').mockImplementation(() => {})
  await draw(<ExportButton href="/admin/audit/export" />)
  await press('Export CSV')
  await settle()

  expect(left.mock.calls).toEqual([['/admin/audit/export']])
})
