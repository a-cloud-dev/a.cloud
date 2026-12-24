import { renderToStaticMarkup } from 'react-dom/server'
import { http } from '@inertiajs/react'
import type { HttpRequestConfig } from '@inertiajs/core'
import { afterEach, expect, test } from 'vitest'
import { httpApi } from '@/http/client'
import type { SearchSettings } from '@/types/api'
import { RemoteConfirmation } from './ConfirmRemoteDialog'
import { draftOf, needsConfirmation, requestOf, startingKinds } from './model'
import { BackfillCard } from './BackfillCard'
import { BacklogCard } from './BacklogCard'

const OFF: SearchSettings = {
  embeddings: { enabled: false, remote: false, endpoint: '', model: '', confirmedBy: null, kinds: [], rerank: false },
  backlog: { pending: 12, claimed: 2, dead: 1 },
  backfill: { running: false, queued: 0, total: 0, source: '', startedAt: 0, finishedAt: 0 },
  vectorsAvailable: true,
  embedderAvailable: true,
}

const original = http.getClient()

afterEach(() => http.setClient(original))

function serve(reply: SearchSettings): HttpRequestConfig[] {
  const seen: HttpRequestConfig[] = []
  http.setClient({
    request: async (config) => {
      seen.push(config)
      return { status: 200, data: JSON.stringify(reply), headers: {} }
    },
  })
  return seen
}

test('the search page keeps remote endpoints behind an explicit confirmation', async () => {
  const remote = { ...draftOf(OFF.embeddings), enabled: true, remote: true, endpoint: ' https://api.example.org/v1 ', model: 'text-embedding-3-small' }
  expect(needsConfirmation(OFF.embeddings, remote)).toBe(true)
  expect(needsConfirmation(OFF.embeddings, { ...remote, remote: false })).toBe(false)
  const confirmed = { ...OFF.embeddings, enabled: true, remote: true, endpoint: 'https://api.example.org/v1', confirmedBy: 1 }
  expect(needsConfirmation(confirmed, draftOf(confirmed))).toBe(false)
  expect(needsConfirmation(confirmed, { ...draftOf(confirmed), endpoint: 'https://other.example.org' })).toBe(true)

  const plain = requestOf(remote, false, null)
  expect(plain).toMatchObject({ remote: true, endpoint: 'https://api.example.org/v1', confirmRemote: false, kinds: null })
  expect(requestOf({ ...remote, enabled: false }, false, null)).toMatchObject({ enabled: false, remote: false, endpoint: '', model: '' })

  const dialog = renderToStaticMarkup(<RemoteConfirmation endpoint="https://api.example.org/v1" initial={startingKinds(OFF.embeddings)} busy={false} onConfirm={() => undefined} onCancel={() => undefined} />)
  expect(dialog).toContain('Data leaves this server')
  expect(dialog).toContain('https://api.example.org/v1')
  expect(dialog).toContain('Also send what apps store (sensitive)')
  expect(dialog).not.toMatch(/aria-label="Apps"/)
  expect(dialog).toMatch(/<button[^>]*disabled[^>]*>[^<]*Confirm and send/)

  const seen = serve({ ...OFF, embeddings: confirmed })
  await httpApi.updateSearchSettings(requestOf(remote, true, ['file']))
  expect(seen[0]).toMatchObject({ method: 'put', url: '/admin/search/settings', data: { confirmRemote: true, kinds: ['file'] } })

  const backlog = renderToStaticMarkup(<BacklogCard backlog={OFF.backlog} />)
  expect(backlog).toContain('Dead letters')
})

test('the backfill card shows progress while it runs and starts it with one post', async () => {
  const running = { running: true, queued: 250, total: 1000, source: 'wiki', startedAt: 1_700_000_000, finishedAt: 0 }
  const html = renderToStaticMarkup(<BackfillCard backfill={running} />)
  expect(html).toContain('width:25%')
  expect(html).toContain('250')
  expect(html).toContain('disabled')
  const idle = renderToStaticMarkup(<BackfillCard backfill={{ ...running, running: false, finishedAt: 1_700_000_100 }} />)
  expect(idle).not.toContain('role="progressbar"')
  const seen = serve({ ...OFF, backfill: running })
  const started = await httpApi.startSearchBackfill()
  expect(started.backfill.running).toBe(true)
  expect(seen[0]?.method).toBe('post')
  expect(seen[0]?.url).toContain('/admin/search/backfill')
})
