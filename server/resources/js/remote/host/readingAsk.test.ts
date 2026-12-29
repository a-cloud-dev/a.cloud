import { describe, expect, it } from 'vitest'
import type { ReadingView } from '@/types/api'
import { settled } from './readingAsk.ts'

const found = (state: ReadingView['state'], kinds: string[] = []): ReadingView => ({ state, kinds, asks: ['application/pdf'], withShared: false, why: null, inAgentKeys: false })
const quiet = { isPressed: false, isLeft: false }
const pressed = { isPressed: true, isLeft: true }

describe('when a.cloud asks to let an app read all files of a kind', () => {
  it('asks a person who was never asked', () => {
    expect(settled(found('notAsked'), quiet)).toBe('ask')
  })

  it('stays away after "not now" until the person presses', () => {
    expect(settled(found('notAsked'), { isPressed: false, isLeft: true })).toBe('leave')
    expect(settled(found('notAsked'), pressed)).toBe('ask')
  })

  it('after "no" asks only on a press of the person', () => {
    expect(settled(found('refused'), quiet)).toBe('denied')
    expect(settled(found('refused'), pressed)).toBe('ask')
  })

  it('asks again only for kinds not yet agreed to', () => {
    expect(settled(found('given', ['application/pdf']), pressed)).toBe('given')
    expect(settled(found('given', ['image/*']), quiet)).toBe('ask')
  })

  it('never asks while the administrator has it off', () => {
    expect(settled(found('switchedOff'), pressed)).toBe('denied')
  })
})
