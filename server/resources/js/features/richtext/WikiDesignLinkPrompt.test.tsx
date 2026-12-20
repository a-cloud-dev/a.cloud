import { Schema } from 'prosemirror-model'
import { EditorState, TextSelection } from 'prosemirror-state'
import { expect, test } from 'vitest'
import { insertLinkParagraph } from './blocks'
import { wikiDesignSource } from './WikiDesignLinkPrompt'

test('only a single positive Drive file ID is accepted on a Wiki edit page', () => {
  expect(wikiDesignSource('/wiki/pages/4/edit?designLink=21')).toBe(21)
  for (const invalid of [
    '/wiki/pages/4?designLink=21',
    '/wiki/pages/4/edit/alternate?designLink=21',
    '/wiki/pages/4/edit?designLink=21&designLink=22',
    '/wiki/pages/4/edit?designLink=-21',
    '/wiki/pages/4/edit?designLink=9007199254740992',
    '/wiki/pages/4/edit?designLink=https://other.example',
    'https://other.example/wiki/pages/4/edit?designLink=21',
  ]) expect(wikiDesignSource(invalid)).toBeNull()
})

test('inserts a generic Design link into a separate draft paragraph without replacing selected text', () => {
  const schema = new Schema({
    nodes: { doc: { content: 'paragraph+' }, paragraph: { content: 'text*' }, text: {} },
    marks: { link: { attrs: { href: {} } } },
  })
  const original = schema.nodes.paragraph!.create(null, schema.text('Existing Wiki content'))
  const doc = schema.nodes.doc!.create(null, original)
  let state = EditorState.create({ schema, doc, selection: TextSelection.create(doc, 2, 8) })
  const link = insertLinkParagraph('/files/21/edit/design', 'Open design')
  expect(link(state, (tr) => { state = state.apply(tr) })).toBe(true)
  expect(state.doc.toJSON()).toEqual({
    type: 'doc',
    content: [original.toJSON(), {
      type: 'paragraph',
      content: [{ type: 'text', text: 'Open design', marks: [{ type: 'link', attrs: { href: '/files/21/edit/design' } }] }],
    }],
  })
  expect(insertLinkParagraph('https://other.example', 'Open design')(state)).toBe(false)
})
