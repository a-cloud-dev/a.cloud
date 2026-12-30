import { describe, expect, it } from 'vitest'
import type { ReadingView } from '@/types/api'
import { settled } from './readingAsk.ts'

const found = (state: ReadingView['state'], kinds: string[] = []): ReadingView => ({ state, kinds, asks: ['application/pdf'], withShared: false, why: null, inAgentKeys: false })
const quiet = { isPressed: false, hasAsked: false }
const pressed = { isPressed: true, hasAsked: false }
const again = { isPressed: true, hasAsked: true }

describe('when a.cloud asks to let an app read all files of a kind', () => {
  it('asks a person who was never asked', () => {
    expect(settled(found('notAsked'), quiet)).toBe('ask')
  })

  it('asks at most once per opening of the page', () => {
    expect(settled(found('notAsked'), again)).toBe('leave')
    expect(settled(found('refused'), again)).toBe('denied')
    expect(settled(found('given', ['image/*']), again)).toBe('leave')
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
