import { afterEach, expect, test } from 'vitest'
import type { WireNode } from '@a-cloud/ui/protocol'
import { cleanup, click, draw } from './testing.dom.tsx'

afterEach(cleanup)

const options = ['ports', 'stores', 'pilots'].map((name) => ({ value: name, label: name }))
const labels = (props: object, events: string[]): WireNode => [2, 'MultiSelectField', { label: 'Labels', values: ['ports'], some: ['pilots'], options, ...props }, events, []]
const option = (name: string) => [...document.querySelectorAll('[role=option]')].find((each) => each.textContent === name)
const state = (name: string) => [option(name)?.getAttribute('aria-selected'), option(name)?.getAttribute('aria-checked')]

test('a press tells the one choice that turned, and what only some have becomes a full tick', async () => {
  const view = await draw([labels({ compact: true }, ['turn'])])
  await click(view.container.querySelector('button'))
  expect([state('ports'), state('stores'), state('pilots')]).toEqual([['true', null], ['false', null], ['false', 'mixed']])

  await click(option('pilots'))
  await click(option('ports'))

  expect(view.sent).toEqual([['turn', { value: 'pilots', on: true }], ['turn', { value: 'ports', on: false }]])
  expect([state('ports'), state('pilots')]).toEqual([['false', null], ['true', null]])
})

test('an app that listens to change still hears all values', async () => {
  const view = await draw([labels({ some: undefined }, ['change'])])
  await click(view.container.querySelector('button'))
  await click(option('stores'))

  expect(view.sent).toEqual([['change', ['ports', 'stores']]])
})

test('opened by the app it is a window that says when it closes', async () => {
  const view = await draw([labels({ open: false }, ['turn', 'close'])])
  expect([view.container.querySelector('button'), document.querySelector('[role=dialog]')]).toEqual([null, null])

  await view.update(labels({ open: true }, ['turn', 'close']))
  await click(option('stores'))
  await click([...document.querySelectorAll('[role=dialog] button')].find((each) => each.textContent === 'Close'))

  expect(view.sent).toEqual([['turn', { value: 'stores', on: true }], ['close', null]])
  expect(document.querySelector('[role=dialog]')).toBeNull()
})

test('one that nobody listens to turns nothing', async () => {
  const view = await draw([labels({ open: true }, ['close'])])
  await click(option('stores'))

  expect([view.sent, state('stores')]).toEqual([[], ['false', null]])
})
