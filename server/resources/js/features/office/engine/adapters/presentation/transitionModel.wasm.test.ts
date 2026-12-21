import { expect, test } from 'vitest'
import { deckWasmBuilt, openDeck } from './realDeck'
import { openKind } from '../realKind'
import { readTransition, startEffect, transitionParams } from './transitionModel'

test.skipIf(!deckWasmBuilt)('saved DeckCraft PPTX retains only the selected slide transition and supports undo', async () => {
  const session = await openDeck()
  const first = await session.query('slide.inspect', { index: 0 })
  expect(first).toHaveProperty('transition')
  await session.run('slide.new')
  const baseline = await session.query('slide.inspect', { index: 1 })
  expect(baseline).toHaveProperty('transition', null)
  const params = transitionParams({ ...startEffect('push'), option: 'r', duration: '1370' }, 1)
  expect(params).not.toBeNull()
  expect(await session.run('transition.set', params)).toBe(true)
  expect(await session.query('slide.inspect', { index: 1 })).toMatchObject({ transition: { kind: 'push', option: 'r', durationMs: 1370 } })
  expect(await session.query('slide.inspect', { index: 0 })).toEqual(first)
  expect(await session.undo()).toBe(true)
  expect(await session.query('slide.inspect', { index: 1 })).toMatchObject({ transition: null })
  expect(await session.redo()).toBe(true)
  const bytes = await session.save('pptx')
  const reopened = await openKind('presentation', 'transitions.pptx', bytes)
  const slide = await reopened.query('slide.inspect', { index: 1 })
  expect(slide).toMatchObject({ transition: { kind: 'push', option: 'r', durationMs: 1370 } })
  if (!slide || typeof slide !== 'object' || !('transition' in slide)) throw new Error('transition unavailable after reopening')
  expect(readTransition(slide.transition)).toEqual({ kind: 'push', option: 'r', duration: '1370' })
})
