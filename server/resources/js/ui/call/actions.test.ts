import { expect, test } from 'vitest'
import { actionKeys, actionsAt, badgeText } from './actions'
import type { CallAction } from './types'

const calls: string[] = []
const action = (id: string, extra: Partial<CallAction> = {}): CallAction => ({ id, label: id, icon: 'chat', onRun: () => calls.push(id), ...extra })

test('actions sit in the bar unless they name their places', () => {
  const actions = [action('chat'), action('copy', { places: ['title'] }), action('layout', { places: ['more', 'bar'] })]
  expect(actionsAt(actions, 'bar').map((entry) => entry.id)).toEqual(['chat', 'layout'])
  expect(actionsAt(actions, 'title').map((entry) => entry.id)).toEqual(['copy'])
  expect(actionsAt(actions, 'more').map((entry) => entry.id)).toEqual(['layout'])
})

test('only actions with a key answer to the keyboard', () => {
  const keys = actionKeys([action('chat', { hotkey: 'c' }), action('copy')])
  expect(Object.keys(keys)).toEqual(['c'])
  keys.c?.()
  expect(calls).toEqual(['chat'])
})

test('a badge stops at 99', () => {
  expect([badgeText(1), badgeText(99), badgeText(100)]).toEqual(['1', '99', '99+'])
})
