import { act } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import type { SearchAnswer } from '@/types/api'
import { Incomplete } from './Incomplete'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const answer = (late: string[]): SearchAnswer => ({ files: [], people: [], late, groups: [], facets: { kinds: [], people: [], dates: [] }, parsed: [], semantic: false, reranked: false, tookMs: 0, nextCursor: null })

let root: Root

beforeEach(() => {
  const container = document.createElement('div')
  document.body.append(container)
  root = createRoot(container)
})

afterEach(async () => {
  await act(async () => root.unmount())
  document.body.replaceChildren()
})

test('a complete answer says nothing about it', async () => {
  await act(async () => root.render(<Incomplete answer={answer([])} state="short" longer={{ href: '/' }} />))
  expect(document.body.textContent).toBe('')
})

test('an incomplete answer offers to search longer, once', async () => {
  const onClick = vi.fn()
  await act(async () => root.render(<Incomplete answer={answer(['file'])} state="short" longer={{ onClick }} />))
  await act(async () => document.querySelector('button')?.click())
  expect(onClick).toHaveBeenCalledOnce()

  await act(async () => root.render(<Incomplete answer={answer(['file'])} state="long" longer={{ onClick }} />))
  expect(document.querySelector('[role=status]')).not.toBeNull()
  expect(document.querySelector('button')).toBeNull()
})
