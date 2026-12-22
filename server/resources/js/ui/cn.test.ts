import { describe, expect, test } from 'vitest'
import { cn } from './cn'

describe('class names of the theme sizes', () => {
  test('the height given last wins over the default height', () => {
    expect(cn('h-full h-row', 'h-dense')).toBe('h-dense')
    expect(cn('size-control', 'size-dense')).toBe('size-dense')
  })
})
