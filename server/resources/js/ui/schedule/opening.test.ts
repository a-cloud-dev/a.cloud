import { expect, test } from 'vitest'
import { openingMinute } from './opening'

const WORK = [[540, 720], [780, 1080]] as const

test('a day opens in the morning while people work and on other days, and near now where nobody has hours', () => {
  expect([openingMinute(720, WORK), openingMinute(null, WORK), openingMinute(1300, [])]).toEqual([450, 450, 1120])
})

test.each([
  ['at night', 60, 0],
  ['early', 420, 240],
  ['when work has ended', 1080, 900],
  ['in the evening', 1300, 1120],
])('a day opens where now is %s', (_, now, top) => {
  expect(openingMinute(now, WORK)).toBe(top)
})

test('the hours of the app decide what is outside', () => {
  expect(openingMinute(1300, [[540, 1380]])).toBe(450)
})
