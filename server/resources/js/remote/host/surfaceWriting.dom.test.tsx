import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import { watchFrameWriting } from '@/ui/dom/frameWriting'
import { LONGEST_WAIT_MS, staysOpen, subscribeRenewal } from './renewal.ts'
import { createSession, type PluginRef } from './session.ts'

const older: PluginRef = { id: 'chat', name: 'Chat', icon: 'note', nav: [], bundle: '/apps/chat/bundle/x.js', digest: 'older' }
const newer: PluginRef = { ...older, digest: 'newer' }
const SECOND = 1000
const MINUTE = 60 * SECOND

beforeEach(() => void vi.useFakeTimers())

afterEach(() => {
  vi.useRealTimers()
  document.body.replaceChildren()
})

function opened() {
  const session = createSession(older, () => ({ post: () => undefined, destroy: () => undefined }))
  const frame = document.body.appendChild(document.createElement('iframe'))
  frame.tabIndex = 0
  frame.focus()
  const field = document.body.appendChild(document.createElement('input'))
  const writing = watchFrameWriting(session, frame)
  return { session, frame, field, writing, waits: () => staysOpen(session, newer) }
}

test('an update waits for a minute after the last word in a surface', () => {
  const { writing, waits } = opened()
  expect(waits()).toBe(false)

  writing.wrote()
  vi.advanceTimersByTime(MINUTE - SECOND)
  expect(waits()).toBe(true)

  vi.advanceTimersByTime(2 * SECOND)
  expect(waits()).toBe(false)
})

test('an update comes when the surface says it was left, and the page is told', () => {
  const { session, writing, waits } = opened()
  const over = vi.fn(() => waits())
  const stop = subscribeRenewal(session, over)
  writing.wrote()
  writing.left()
  expect(waits()).toBe(true)

  vi.advanceTimersByTime(400)

  expect(over).toHaveLastReturnedWith(false)
  stop()
})

test('an update comes when somebody goes from the surface to the page around it', () => {
  const { field, writing, waits } = opened()
  writing.wrote()

  field.focus()
  vi.advanceTimersByTime(400)

  expect(waits()).toBe(false)
})

test('a surface that says without end that somebody writes gets the update in the end', () => {
  const { session, writing, waits } = opened()
  const over = vi.fn(() => waits())
  const stop = subscribeRenewal(session, over)
  waits()
  for (let passed = 0; passed < LONGEST_WAIT_MS - SECOND; passed += SECOND) {
    writing.wrote()
    vi.advanceTimersByTime(SECOND)
  }
  expect(waits()).toBe(true)

  writing.wrote()
  vi.advanceTimersByTime(2 * SECOND)

  expect(over).toHaveLastReturnedWith(false)
  writing.wrote()
  expect(waits()).toBe(false)
  stop()
})

test('whoever has written for long before the update came still gets the whole wait', () => {
  const { writing, waits } = opened()
  for (let passed = 0; passed < 2 * LONGEST_WAIT_MS; passed += 30 * SECOND) {
    writing.wrote()
    vi.advanceTimersByTime(30 * SECOND)
  }

  expect(waits()).toBe(true)
})

test('a surface without the keyboard, one that floods and one that is gone hold nothing back', () => {
  const { frame, field, writing, waits } = opened()
  field.focus()
  writing.wrote()
  expect(waits()).toBe(false)

  frame.focus()
  for (let count = 0; count < 50; count += 1) writing.left()
  writing.wrote()
  expect(waits()).toBe(false)

  vi.advanceTimersByTime(2 * SECOND)
  writing.wrote()
  expect(waits()).toBe(true)
  writing.stop()
  expect(waits()).toBe(false)
})
