import { expect, test } from 'vitest'
import { NOTHING_TYPED, send, told, type } from './toldText'

test('an answer to earlier words does not take away what was typed since', () => {
  const typed = type(send(type(NOTHING_TYPED, 'ti'), 'ti'), 'tide')
  expect(told(typed, 'ti').text).toBe('tide')
})

test('the answer to the last words leaves the field to the page', () => {
  expect(told(send(type(NOTHING_TYPED, 'tide'), 'tide'), 'tide')).toEqual(NOTHING_TYPED)
})

test('going back shows the words of that address', () => {
  const answered = told(send(type(NOTHING_TYPED, 'tide'), 'tide'), 'tide')
  expect(told(type(answered, 'tides'), 'harbour').text).toBeNull()
})
