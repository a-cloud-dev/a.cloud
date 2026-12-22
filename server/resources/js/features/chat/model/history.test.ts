import { describe, expect, test } from 'vitest'
import { WINDOW_MAX, WINDOW_STEP, canLoadEarlier, sinceOf, widerWindow } from './history'

describe('history window', () => {
  test('the window grows by 160 messages and stops at 1000', () => {
    expect(widerWindow(80)).toBe(80 + WINDOW_STEP)
    expect(widerWindow(950)).toBe(WINDOW_MAX)
  })

  test('older messages can be loaded only while there are more and the window is not full', () => {
    expect(canLoadEarlier(true, 80)).toBe(true)
    expect(canLoadEarlier(false, 80)).toBe(false)
    expect(canLoadEarlier(true, WINDOW_MAX)).toBe(false)
  })

  test('a date field becomes the local midnight in milliseconds, anything else is refused', () => {
    expect(sinceOf('2026-12-16')).toBe(new Date(2026, 11, 16).getTime())
    expect(sinceOf('16.12.2026')).toBeNull()
    expect(sinceOf('')).toBeNull()
  })
})
