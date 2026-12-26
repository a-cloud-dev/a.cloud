import '../testing/dom'
import type { Command } from 'prosemirror-state'
import { expect, test } from 'vitest'
import { insertText } from '../commands/insert'
import { createCompactEngine } from '../engine/compact'
import { insertAppBlock, insertCodeBlock, insertDue, insertEmbed, insertExpand, insertMention, insertPanel, insertToc } from './blocks'

function after(text: string, command: Command) {
  const engine = createCompactEngine(null, { readOnly: false, label: 'x', lang: 'en', onChange: () => undefined })
  if (text) engine.exec(insertText(text))
  expect(engine.exec(command)).toBe(true)
  engine.exec(insertText('|'))
  return engine.getState().doc.toString()
}

test.each<[string, Command, string, string]>([
  ['a panel', insertPanel('info'), 'doc(panel(paragraph("|")), paragraph)', 'doc(paragraph("a"), panel(paragraph("|")), paragraph)'],
  ['a part to unfold', insertExpand(), 'doc(expand(expandTitle("|"), paragraph), paragraph)', 'doc(paragraph("a"), expand(expandTitle("|"), paragraph), paragraph)'],
  ['code', insertCodeBlock(), 'doc(codeBlock("|"), paragraph)', 'doc(paragraph("a"), codeBlock("|"), paragraph)'],
  ['the contents', insertToc(), 'doc(toc, paragraph("|"))', 'doc(paragraph("a"), toc, paragraph("|"))'],
  ['a block of an app', insertAppBlock('k'), 'doc(appBlock, paragraph("|"))', 'doc(paragraph("a"), appBlock, paragraph("|"))'],
  ['a file', insertEmbed('fileEmbed', { name: 'a' }), 'doc(fileEmbed, paragraph("|"))', 'doc(paragraph("a"), fileEmbed, paragraph("|"))'],
])('%s takes the place of an empty line or stands below, and writing goes on', (_name, command, empty, below) => {
  expect(after('', command)).toBe(empty)
  expect(after('a', command)).toBe(below)
})

test('a date and a person stand in the line with a space behind', () => {
  expect(after('a ', insertDue('2026-01-01'))).toBe('doc(paragraph("a ", due, " |"))')
  expect(after('a @A', insertMention(1, 'Ada', { from: 3, to: 5 }))).toBe('doc(paragraph("a ", mention, " |"))')
})
