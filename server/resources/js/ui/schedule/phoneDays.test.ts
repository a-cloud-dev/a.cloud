import { describe, expect, test } from 'vitest'
import { phoneDays } from './phoneDays'
import { dayOfIso, formatLocalDate } from './time'

const shown = (date: string, hidden: number[] = []) => {
  const { days, earlier, later } = phoneDays(dayOfIso(date), 1, hidden)
  return [days.map(formatLocalDate).map((day) => day.slice(8)).join(' '), formatLocalDate(earlier).slice(8), formatLocalDate(later).slice(8)]
}

describe('the days of a week on a phone', () => {
  test('are three of that week, so the entries of the week cover them', () => {
    expect(shown('2026-06-17')).toEqual(['15 16 17', '14', '18'])
    expect(shown('2026-06-18')).toEqual(['18 19 20', '15', '21'])
    expect(shown('2026-06-21')).toEqual(['19 20 21', '18', '22'])
  })

  test('leave out hidden weekdays', () => {
    expect(shown('2026-06-18', [6, 7])).toEqual(['17 18 19', '15', '22'])
  })
})
