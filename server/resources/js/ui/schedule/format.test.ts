import { expect, test } from 'vitest'
import { clockLocale, makeFormatter } from './format'

const at = (text: string) => Date.parse(`2026-06-17T${text}:00Z`)
const plain = (text: string) => text.replace(/\s/g, ' ')

test('a range names the half of the day once when both ends share it', () => {
  const { timeRange } = makeFormatter('en', 'UTC')
  expect(plain(timeRange(at('09:00'), at('10:00')))).toBe('9:00 – 10:00 AM')
  expect(plain(timeRange(at('11:00'), at('13:00')))).toBe('11:00 AM – 1:00 PM')
})

test('a range over midnight shows no dates', () => {
  const { timeRange } = makeFormatter('de', 'UTC')
  expect(plain(timeRange(at('22:00'), at('22:00') + 4 * 3_600_000))).not.toMatch(/17|18/)
})

test('the chosen clock wins over the one of the language', () => {
  const said = (locale: string, clock: 'auto' | '12' | '24') => {
    const { hourLabel, hour12, timeIn } = makeFormatter(clockLocale(locale, clock), 'UTC')
    return [hourLabel(13), timeIn(Date.UTC(2027, 0, 1, 9), 'UTC'), hour12].map((part) => String(part).replace(/\s/g, ' '))
  }
  expect(said('en', '24')).toEqual(['13:00', '09:00', 'false'])
  expect(said('de', '12')).toEqual(['1 PM', '9:00 AM', 'true'])
  expect(said('en', 'auto')).toEqual(['1 PM', '9:00 AM', 'true'])
})

test('the month writes a time as short as it can, and leaves the 24 hours as they are', () => {
  const said = (locale: string, time: string) => makeFormatter(locale, 'UTC').timeTight(at(time))
  expect([said('en', '10:00'), said('en', '13:30'), said('en', '00:00')]).toEqual(['10am', '1:30pm', '12am'])
  expect(said('de', '10:00')).toBe('10:00')
})

test('one time is written alike in the grid, in the card and in a field', () => {
  const { time, timeRange, dateTimeRange } = makeFormatter('de', 'UTC')
  const day = Math.floor(at('06:00') / 86_400_000)
  expect([time(at('06:00')), plain(timeRange(at('06:00'), at('06:50')))]).toEqual(['06:00', '06:00 – 06:50'])
  expect(plain(dateTimeRange(at('06:00'), at('06:50'), false, day, day + 1))).toMatch(/· +06:00 – 06:50$/)
})
