import { describe, expect, test } from 'vitest'
import { claimMousePointer } from './useGestures'

function press(pointerType: string): string[] {
  const done: string[] = []
  claimMousePointer({
    pointerType,
    preventDefault: () => done.push('default prevented'),
    currentTarget: {
      focus: () => done.push('focused'),
      ownerDocument: { getSelection: () => ({ removeAllRanges: () => done.push('selection cleared') }) },
    },
  })
  return done
}

describe('claimMousePointer', () => {
  test('a mouse press keeps the browser from selecting and takes the focus', () => {
    expect(press('mouse')).toEqual(['default prevented', 'selection cleared', 'focused'])
  })

  test('touch and pen presses are left to the browser so that the page still pans', () => {
    expect(press('touch')).toEqual([])
    expect(press('pen')).toEqual([])
  })
})
