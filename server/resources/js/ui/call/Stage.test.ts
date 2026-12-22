import { describe, expect, test } from 'vitest'
import { columnsFor } from './Stage'

describe('the call grid', () => {
  test('columns grow with the number of people and stay at four from ten', () => {
    const columns = [0, 1, 2, 3, 4, 5, 9, 10, 40].map(columnsFor)
    expect(columns).toEqual([1, 1, 2, 2, 2, 3, 3, 4, 4])
  })
})
