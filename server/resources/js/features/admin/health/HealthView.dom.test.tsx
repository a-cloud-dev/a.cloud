import { beforeEach, expect, test } from 'vitest'
import type { HealthCheckView } from '@/types/api'
import { answerErrors, answerWith, draw, press, startPage } from '@/test-page'
import { HealthView } from './HealthView'

const SEARCH: HealthCheckView = { id: 'search', status: 'warning', facts: [{ key: 'dead', value: '3' }, { key: 'pending', value: '0' }] }

beforeEach(startPage)

test('says why search gave up and tries again on a click', async () => {
  const seen = answerWith(() => answerErrors({}))
  const givenUp = [{ reason: 'storage failure', count: 2 }, { reason: '', count: 1 }]
  await draw(<HealthView checks={[SEARCH]} givenUp={givenUp} />)
  expect(document.body.textContent).toContain('2 items: storage failure')
  expect(document.body.textContent).toContain('1 item: The work broke off before it ended')
  await press('Try again')
  expect(seen).toHaveLength(1)
  expect(seen[0]).toMatchObject({ method: 'post', url: expect.stringContaining('/admin/search/retry') })
})
