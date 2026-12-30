import { act } from 'react'
import { beforeEach, expect, test, vi } from 'vitest'
import type { ImportRowView, SearchSettings } from '@/types/api'
import { answerErrors, answerWith, control, draw, field, press, startPage, type } from '@/test-page'
import { BackfillCard } from './search/BackfillCard'
import { EmbeddingsCard } from './search/EmbeddingsCard'
import { ImportDialog } from './users/ImportDialog'
import { InviteDialog } from './users/InviteDialog'

vi.mock('@inertiajs/react', async (original) => ({
  ...(await original<typeof import('@inertiajs/react')>()),
  usePage: () => ({ props: { me: { showsPosition: true }, passwordMinLength: 16 }, url: '/admin' }),
}))

const SEARCH: SearchSettings = {
  embeddings: { enabled: false, remote: false, endpoint: '', model: '', confirmedBy: null, kinds: [], rerank: false },
  backlog: { pending: 0, claimed: 0, dead: 0 },
  backfill: { running: false, queued: 0, total: 0, source: '', startedAt: 0, finishedAt: 0 },
  vectorsAvailable: true,
  embedderAvailable: true,
}
const ROW: ImportRowView = { line: 2, username: 'ben', displayName: 'Ben', email: null, title: '', department: '', groups: [], quotaBytes: null, problems: [], created: false, generatedPassword: null }

beforeEach(startPage)

const settle = () => act(() => new Promise<void>((done) => setTimeout(done, 20)))
const said = () => document.body.textContent ?? ''

async function go(name: string) {
  await press(name)
  await settle()
}

function answers(...sent: (object | 'refused')[]) {
  return answerWith((request) => {
    if (request.method === 'get') return answerErrors({})
    const next = sent.shift()
    return next === 'refused' ? { status: 422, data: JSON.stringify({ code: 'invalid', message: '' }) } : { status: 200, data: JSON.stringify(next ?? null) }
  })
}

test('a refused invitation says why at the address, the next one shows its link', async () => {
  const seen = answers('refused', { invitation: {}, link: 'https://cloud.example/invite/1' })
  await draw(<InviteDialog groups={[]} onClose={() => undefined} />)
  await type('Email address', 'ben@example.org')
  await go('Create invitation')
  expect(field('Email address').getAttribute('aria-invalid')).toBe('true')
  await go('Create invitation')

  expect(seen[0]?.data).toMatchObject({ email: 'ben@example.org', groupIds: [], quotaBytes: null, validDays: 7 })
  expect(field('Invitation link').value).toBe('https://cloud.example/invite/1')
})

test('a file is checked first, and a failure while creating keeps what was checked', async () => {
  const seen = answers({ rows: [ROW], created: 0 }, 'refused', { rows: [{ ...ROW, created: true }], created: 1 })
  await draw(<ImportDialog onClose={() => undefined} />)
  await act(async () => {
    const area = document.querySelector('textarea')
    Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value')?.set?.call(area, 'username\nben')
    area?.dispatchEvent(new Event('input', { bubbles: true }))
  })
  await go('Check the file')
  expect(said()).toContain('1 of 1 lines are ready')
  await go('Create 1 accounts')
  expect(said()).toContain('This value is not valid')
  expect(said()).toContain('1 of 1 lines are ready')
  await go('Create 1 accounts')

  expect(seen.filter((request) => request.method === 'post').map((request) => request.data)).toEqual([true, false, false].map((dryRun) => ({ csv: 'username\nben', dryRun, allOrNothing: false })))
  expect(said()).toContain('1 accounts created')
})

test('indexing that cannot start may be tried again', async () => {
  const seen = answerWith(() => ({ status: 500, data: '{}' }))
  await draw(<BackfillCard backfill={SEARCH.backfill} />)
  await go('Index everything')

  expect(seen).toHaveLength(1)
  expect(control('Index everything').hasAttribute('disabled')).toBe(false)
})

test('refused search settings close the question, keep what was typed and drop the reason with the next change', async () => {
  answerWith(() => answerErrors({ endpoint: 'invalid' }))
  await draw(<EmbeddingsCard settings={SEARCH} />)
  await press('Search by meaning')
  await act(async () => document.querySelectorAll<HTMLElement>('[role="radio"]')[1]?.click())
  await type('Service address', 'https://api.example.org/v1')
  await type('Model name', 'small')
  await press('Save')
  await act(async () => [...document.querySelectorAll<HTMLElement>('[role="dialog"] [role="checkbox"], [role="dialog"] input[type="checkbox"]')].at(-1)?.click())
  await go('Confirm and send')
  expect(document.querySelector('[role="dialog"]')).toBeNull()
  expect(said()).toContain('The change was not saved')
  await type('Model name', 'large')

  expect(said()).not.toContain('The change was not saved')
  expect(document.querySelector('[role="dialog"]')).toBeNull()
  expect(field('Service address').value).toBe('https://api.example.org/v1')
})
