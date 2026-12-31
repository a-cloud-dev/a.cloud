import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import { watchFrameWriting } from '@/ui/dom/frameWriting'
import { staysOpen, subscribeRenewal } from './renewal.ts'
import { createSession, type PluginRef } from './session.ts'

const older: PluginRef = { id: 'chat', name: 'Chat', icon: 'note', nav: [], bundle: '/apps/chat/bundle/x.js', digest: 'older' }
const newer: PluginRef = { ...older, digest: 'newer' }
const SECOND = 1000
const HOUR = 60 * 60 * SECOND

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
  const button = document.body.appendChild(document.createElement('button'))
  const writing = watchFrameWriting(session, frame)
  return { session, frame, button, writing, waits: () => staysOpen(session, newer) }
}

test('an update waits for whoever wrote in a surface until they leave it, however long nobody writes', () => {
  const { button, writing, waits } = opened()
  expect(waits()).toBe(false)

  writing.wrote()
  vi.advanceTimersByTime(HOUR)
  expect(waits()).toBe(true)

  button.focus()
  vi.advanceTimersByTime(400)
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
  const { button, writing, waits } = opened()
  writing.wrote()

  button.focus()
  vi.advanceTimersByTime(400)

  expect(waits()).toBe(false)
})

test('a surface that says without end that somebody writes gets the update once the keyboard is elsewhere', () => {
  const { session, button, writing, waits } = opened()
  const over = vi.fn(() => waits())
  const stop = subscribeRenewal(session, over)
  writing.wrote()
  button.focus()

  for (let passed = 0; passed < 3 * SECOND; passed += SECOND) {
    writing.wrote()
    vi.advanceTimersByTime(SECOND)
  }

  expect(over).toHaveLastReturnedWith(false)
  stop()
})

test('a surface without the keyboard, one that floods and one that is gone hold nothing back', () => {
  const { frame, button, writing, waits } = opened()
  button.focus()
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
