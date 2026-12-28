import { afterEach, describe, expect, test, vi } from 'vitest'
import type { WireNode } from '@a-cloud/ui/protocol'
import { cleanup, draw } from './testing.dom.tsx'

vi.mock('./richtext.tsx', () => new Promise(() => undefined))

afterEach(() => cleanup())

const text = { type: 'doc', content: [{ type: 'heading', attrs: { level: 2 }, content: [{ type: 'text', text: 'Arrivals' }] }, { type: 'paragraph', content: [{ type: 'text', text: 'Berth 4' }] }, { type: 'paragraph' }] }
const place = async (props: object, events: string[]) => {
  const node: WireNode = [2, 'RichText', { label: 'Comment', value: null, ...props }, events, []]
  return (await draw([node])).container
}

describe('the place of formatted text that is still loading', () => {
  test('already has its words, a line for each block', async () => {
    const container = await place({ value: text, readOnly: true }, [])
    expect([...container.querySelectorAll('p')].map((line) => line.textContent)).toEqual(['Arrivals', 'Berth 4', '\u00a0'])
  })

  test('is one line for something short, with its words', async () => {
    const container = await place({ variant: 'field', tools: 'marked', placeholder: 'Write a comment' }, ['change'])
    expect(container.querySelector('.min-h-control')?.textContent).toBe('Write a comment')
    expect(container.querySelector('.min-h-24')).toBeNull()
  })

  test('has the box of an empty description, and the room of a composer with its bar', async () => {
    expect((await place({ placeholder: 'Describe it' }, ['save'])).textContent).toBe('Describe it')
    cleanup()
    expect((await place({}, ['change'])).querySelector('.min-h-24')).not.toBeNull()
  })
})
