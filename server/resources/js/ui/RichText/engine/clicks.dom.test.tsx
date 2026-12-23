import { afterEach, expect, test, vi } from 'vitest'
import { toggleList } from '../commands/lists'
import { richTextLabels } from '../labels'
import type { DocNode } from '../model/wire'
import { RichTextSession } from '../document/session'
import { createCompactEngine } from './compact'

function checklist(): DocNode {
  const engine = createCompactEngine(null, { readOnly: false, label: 'x', lang: 'en', onChange: () => undefined })
  engine.exec(toggleList('check'))
  return engine.model().doc
}

function shown(readOnly: boolean, tickable?: boolean) {
  const change = vi.fn<(value: DocNode | null) => void>()
  const session = new RichTextSession({ value: checklist(), readOnly, tickable, labels: richTextLabels((key) => key), lang: 'en', onNavigate: () => undefined })
  session.listen({ change, refuse: () => undefined })
  const engine = session.rich?.engine
  if (!engine) throw new Error('no engine')
  const host = document.createElement('div')
  document.body.append(host)
  engine.attach(host)
  const view = engine.getView()
  if (!view) throw new Error('no view')
  view.posAtCoords = () => ({ pos: 1, inside: 0, affinity: 0 })
  const box = host.querySelector('[data-check]')
  if (!box) throw new Error('no checkbox')
  box.dispatchEvent(new MouseEvent('mousedown', { bubbles: true }))
  return change
}

afterEach(() => document.body.replaceChildren())

test('a writer ticks an item of a checklist', () => {
  expect(shown(false)).toHaveBeenCalledOnce()
})

test('a reader who may tick gets the new text', () => {
  expect(shown(true, true)).toHaveBeenCalledOnce()
})

test('a reader who may not tick changes nothing', () => {
  expect(shown(true)).not.toHaveBeenCalled()
})
