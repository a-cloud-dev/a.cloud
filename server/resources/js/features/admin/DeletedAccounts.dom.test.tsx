import { beforeEach, expect, test } from 'vitest'
import type { DeletedAccountView } from '@/types/api'
import { answerErrors, answerWith, draw, press, startPage } from '@/test-page'
import { SnackbarHost } from '@/ui/Snackbar'
import { DeletedAccounts } from './DeletedAccounts'

const LEAVER: DeletedAccountView = { id: 9, username: 'leaver', displayName: 'Lea Verson', deletedAt: 0, purgeAt: 0, files: 3, bytes: 10 }

beforeEach(startPage)

test('an account that could not be deleted in time says so and that nothing was deleted', async () => {
  const seen = answerWith(() => answerErrors({ user: 'account_not_deleted' }))
  await draw(
    <>
      <DeletedAccounts accounts={[LEAVER]} />
      <SnackbarHost />
    </>,
  )

  await press('Erase now')

  await expect.poll(() => document.body.textContent).toContain('too large to delete in one go')
  expect(document.body.textContent).toContain('Nothing was deleted.')
  expect(seen[0]?.url).toMatch(/\/admin\/users\/9\/purge$/)
})
