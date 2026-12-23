import { expect, test } from 'vitest'
import { accepts } from './accepts'

const photo = { name: 'Pier.JPG', type: 'image/jpeg' }

test('takes what the list of types and endings names, and everything without one', () => {
  expect([undefined, 'image/*', '.jpg', 'image/jpeg', 'application/pdf, .txt'].map((accept) => accepts(accept, photo))).toEqual([true, true, true, true, false])
})
