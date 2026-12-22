import { describe, expect, test } from 'vitest'
import { activeTrigger, insertItem, matchingItems } from './triggers'

const people = { char: '@', label: 'Members', emptyText: 'Nobody', items: [{ id: 'a', label: 'Anna Weber', detail: '@anna' }, { id: 'b', label: 'Bob Stone', detail: '@bob' }] }
const commands = { char: '/', label: 'Commands', emptyText: 'None', items: [{ id: 'poll', label: 'poll' }] }

describe('triggers', () => {
  test('a character at the start or after a space opens its list with the typed query', () => {
    expect(activeTrigger([people], 'Hi @an', 6)).toMatchObject({ start: 3, query: 'an' })
    expect(activeTrigger([people], '@', 1)).toMatchObject({ start: 0, query: '' })
  })

  test('a character inside a word or followed by a space opens nothing', () => {
    expect(activeTrigger([people], 'mail@an', 7)).toBeNull()
    expect(activeTrigger([people], 'Hi @an ba', 9)).toBeNull()
  })

  test('with several lists the one next to the caret is open', () => {
    expect(activeTrigger([people, commands], '/po', 3)?.trigger.char).toBe('/')
    expect(activeTrigger([people, commands], '/poll @a', 8)?.trigger.char).toBe('@')
  })

  test('items match by name or detail, at most six', () => {
    const names = (text: string) => matchingItems({ trigger: people, start: 0, query: text }).map((item) => item.id)
    expect(names('WEB')).toEqual(['a'])
    expect(names('bob')).toEqual(['b'])
    expect(names('')).toEqual(['a', 'b'])
    const many = { ...people, items: Array.from({ length: 9 }, (_, n) => ({ id: `${n}`, label: `N${n}` })) }
    expect(matchingItems({ trigger: many, start: 0, query: '' })).toHaveLength(6)
  })

  test('picking an item replaces the query with the name and moves the caret behind it', () => {
    expect(insertItem('Hi @an there', { trigger: people, start: 3, query: 'an' }, 6, { id: 'a', label: 'Anna Weber' })).toEqual({ text: 'Hi @Anna Weber  there', caret: 15 })
  })
})
