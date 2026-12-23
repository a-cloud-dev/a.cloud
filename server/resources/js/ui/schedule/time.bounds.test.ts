import { describe, expect, test } from 'vitest'
import { ensureTemporal } from './temporal'
import { zoneTable } from './time'

describe('a date far outside the calendar', () => {
  test('does not make the clock walk there', async () => {
    await ensureTemporal()
    const started = performance.now()
    const table = zoneTable('Europe/Berlin')
    expect(table.offsetAt(Date.UTC(200000, 0, 1))).toBeGreaterThan(0)
    expect(table.offsetAt(Date.UTC(-100000, 0, 1))).toBeGreaterThan(0)
    expect(table.offsetAt(Date.UTC(2150, 6, 1))).toBe(7_200_000)
    expect(performance.now() - started).toBeLessThan(2000)
  })
})
