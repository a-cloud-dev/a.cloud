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

const attached: { destroy: () => void }[] = []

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
  attached.push(view)
  const box = host.querySelector('[data-check]')
  if (!box) throw new Error('no checkbox')
  box.dispatchEvent(new MouseEvent('mousedown', { bubbles: true }))
  return change
}

afterEach(() => {
  attached.splice(0).forEach((view) => view.destroy())
  document.body.replaceChildren()
})

test('a writer ticks an item of a checklist', () => {
  expect(shown(false)).toHaveBeenCalledOnce()
})

test('a reader who may tick gets the new text', () => {
  expect(shown(true, true)).toHaveBeenCalledOnce()
})

test('a reader who may not tick changes nothing', () => {
  expect(shown(true)).not.toHaveBeenCalled()
})

const boxes = () => [...document.querySelectorAll<HTMLInputElement>('input[type="checkbox"]')]

test('a reader who may tick has a real checkbox for the keyboard, which tells the new text', () => {
  const change = shown(true, true)
  change.mockClear()
  const [box] = boxes()

  expect(boxes()).toHaveLength(1)
  expect(box?.disabled).toBe(false)
  expect(box?.checked).toBe(true)
  box?.click()

  expect(change).toHaveBeenCalledOnce()
  expect(boxes()[0]?.checked).toBe(false)
})

test('a reader who may not tick hears the state and cannot change it', () => {
  shown(true)

  expect(boxes()[0]?.disabled).toBe(true)
  expect(boxes()[0]?.checked).toBe(false)
})

test('a writer ticks by clicking the drawn box, without a second one', () => {
  shown(false)

  expect(boxes()).toHaveLength(0)
})
