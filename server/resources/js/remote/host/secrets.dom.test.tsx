import { afterEach, expect, test } from 'vitest'
import { applyCommit, emptyTree } from '@a-cloud/ui/check'
import type { WireNode } from '@a-cloud/ui/protocol'
import { hushed, secretsIn, withoutSecrets } from './secrets.ts'
import { cleanup, click, draw, typeIn } from './testing.dom.tsx'

afterEach(cleanup)

const KEY = 'tide-4711'
const field = (more: object = {}): WireNode => [2, 'TextField', { label: 'Key', value: KEY, secret: true, ...more }, ['change'], []]

test('a secret is hidden until somebody asks to see it, and no browser fills or keeps it', async () => {
  const view = await draw([field()])
  const input = view.container.querySelector('input')
  expect([input?.type, input?.autocomplete, input?.getAttribute('spellcheck')]).toEqual(['password', 'new-password', 'false'])

  await click(view.container.querySelector('button'))
  expect(input?.type).toBe('text')

  await typeIn(input, 'ebb-12')
  expect(view.sent).toEqual([['change', 'ebb-12']])
})

test('several lines are no reason to show a secret', async () => {
  const view = await draw([field({ multiline: true })])
  expect([view.container.querySelector('textarea'), view.container.querySelector('input')?.type]).toEqual([null, 'password'])
})

test('what an app remembers and what a report says hold no secret', () => {
  const tree = applyCommit(emptyTree, { nodes: [[1, 'Stack', {}, [], [2, 3]], field(), [3, 'TextField', { label: 'Name', value: 'Harbour' }, ['change'], []]], roots: [1] }, () => true)
  const secrets = secretsIn(tree)

  expect(withoutSecrets({ name: 'Harbour', keys: [KEY, `Bearer ${KEY}`], count: 2 }, secrets)).toEqual({ name: 'Harbour', keys: ['', ''], count: 2 })
  expect(hushed(`refused ${KEY} twice: ${KEY}`, secrets)).toBe('refused \u2026 twice: \u2026')
})
