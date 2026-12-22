import { describe, expect, test } from 'vitest'
import { insertText } from '../commands/insert'
import { createCompactEngine } from '../engine/compact'

const engineWith = () => createCompactEngine(null, { readOnly: false, label: 'x', lang: 'en', onChange: () => undefined })

describe('suggestion triggers', () => {
  test('typing a trigger and its query tells the menu', () => {
    const engine = engineWith()
    engine.exec(insertText('a '))
    let told = 0
    engine.subscribe(() => (told += 1))

    engine.exec(insertText('/'))
    engine.exec(insertText('h'))

    expect(told).toBe(2)
  })
})
