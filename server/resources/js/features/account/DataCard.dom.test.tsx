import { act } from 'react'
import { beforeEach, expect, test } from 'vitest'
import { finishConfirmation } from '@/http/confirmation'
import { answerErrors, answerWith, draw, press, startPage, type } from '@/test-page'
import { later } from '@/ui/timers'
import { DataCard } from './DataCard'

const settle = () => act(() => new Promise<void>((done) => void later(done, 20)))

beforeEach(startPage)

test('without a password the account is deleted only after the person confirmed who they are', async () => {
  const errors: Record<string, string>[] = [{ confirmation: 'confirmation_required' }, {}]
  const seen = answerWith(() => answerErrors(errors.shift() ?? {}))
  await draw(<DataCard username="anna" withPassword={false} />)
  await press('Delete account')
  await type('Type your username (anna) to confirm', 'anna')
  await press('Delete my account')
  await settle()
  expect(seen).toHaveLength(1)

  await act(async () => finishConfirmation())
  await settle()

  expect(seen).toHaveLength(2)
  expect(seen[1]).toMatchObject({ method: 'delete', url: expect.stringContaining('/account') })
})
