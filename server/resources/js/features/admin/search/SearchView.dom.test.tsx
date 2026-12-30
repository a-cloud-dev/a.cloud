import { beforeEach, expect, test, vi } from 'vitest'
import type { SearchSettings } from '@/types/api'
import { answerErrors, answerWith, draw, press, startPage } from '@/test-page'
import { BackfillCard } from './BackfillCard'
import { EmbeddingsCard } from './EmbeddingsCard'

vi.mock('@inertiajs/react', async (original) => ({
  ...(await original<typeof import('@inertiajs/react')>()), usePoll: () => undefined,
}))

const SETTINGS: SearchSettings = {
  embeddings: { enabled: false, remote: false, endpoint: '', model: '', confirmedBy: null, kinds: [], rerank: false },
  backlog: { pending: 0, claimed: 0, dead: 0 },
  backfill: { running: false, queued: 0, total: 0, source: '', startedAt: 0, finishedAt: 0 },
  vectorsAvailable: true,
  embedderAvailable: true,
}

beforeEach(startPage)

test('turning the search by meaning on is saved as a form', async () => {
  const seen = answerWith(() => answerErrors({}))
  await draw(<EmbeddingsCard settings={SETTINGS} />)
  await press('Search by meaning')
  await press('Save')
  expect(seen[0]).toMatchObject({ method: 'put', url: expect.stringContaining('/admin/search/settings') })
  expect(seen[0]?.data).toMatchObject({ enabled: true, confirmRemote: false, kinds: null })
})

test('the backfill is started with one post', async () => {
  const seen = answerWith(() => answerErrors({}))
  await draw(<BackfillCard backfill={SETTINGS.backfill} />)
  await press('Index everything')
  expect(seen).toHaveLength(1)
  expect(seen[0]).toMatchObject({ method: 'post', url: expect.stringContaining('/admin/search/backfill') })
})

test('a stored address without https is said to get no text', async () => {
  const stored = { ...SETTINGS.embeddings, enabled: true, remote: true, endpoint: 'http://embed.example/v1', model: 'm' }
  await draw(<EmbeddingsCard settings={{ ...SETTINGS, embeddings: stored }} />)
  expect(document.body.textContent).toContain('This address does not use https')
})
