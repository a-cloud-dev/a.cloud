import '../testing/dom'
import { expect, test } from 'vitest'
import { insertText } from '../commands/insert'
import { createCompactEngine } from '../engine/compact'
import { detect } from './trigger'

const found = (text: string) => {
  const engine = createCompactEngine(null, { readOnly: false, label: 'x', lang: 'en', onChange: () => undefined })
  engine.exec(insertText(text))
  return detect(engine.getState())
}

test.each([
  ['a /h', 'slash', 'h'],
  ['@Ada', 'mention', 'Ada'],
  ['see #HAR-12', 'issue', 'HAR-12'],
  ['see [[Ber', 'page', 'Ber'],
])('%s asks for suggestions', (text, kind, query) => {
  expect(found(text)).toMatchObject({ kind, query, to: text.length + 1 })
})

test.each(['a/h', 'mail@example.org', '@Ada came', '[Ber'])('%s asks for none', (text) => {
  expect(found(text)).toBeNull()
})
