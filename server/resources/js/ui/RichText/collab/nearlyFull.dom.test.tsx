import { afterEach, expect, test } from 'vitest'
import { DOCUMENT_BYTES } from '@a-cloud/ui/protocol'
import { insertText } from '../commands/insert'
import { bytesIn } from '../document/size'
import { richTextLabels } from '../labels'
import type { DocNode } from '../model/wire'
import { createLiveText, type LiveText } from './live'
import { TestRoom } from './testing/testRoom'

const labels = richTextLabels((key) => key)
const FRAME = 400
let opened: LiveText[] = []
let names = 0

const wait = (ms = 60) => new Promise((resolve) => setTimeout(resolve, ms))
const text = (characters: number): DocNode => ({ type: 'doc', content: [{ type: 'paragraph', content: [{ type: 'text', text: 'x'.repeat(characters) }] }] })

async function enter(room: TestRoom, value: DocNode) {
  const told: (DocNode | null)[] = []
  const refused: string[] = []
  const live = createLiveText({ place: 'draft/1', join: room.join(`m${++names}`), value: () => value, labels: () => labels, onSave: (next) => told.push(next), onRefused: () => undefined, newName: () => `b${++names}` })
  opened = [...opened, live]
  live.collab.start()
  await wait()
  const { text: session } = live.open()
  const engine = session.rich?.engine
  if (!engine) throw new Error('no editor')
  engine.attach(document.body.appendChild(document.createElement('div')))
  session.listen({ change: () => undefined, refuse: (problem) => void refused.push(problem) })
  await wait()
  return { live, session, engine, told, refused, words: () => engine.getState().doc.textContent }
}

afterEach(() => {
  opened.forEach((live) => live.stop())
  opened = []
})

test('two who fill a text at the same moment both read that it is too long, and no word is lost', async () => {
  const room = new TestRoom()
  const start = text(DOCUMENT_BYTES - FRAME)
  const [one, two] = [await enter(room, start), await enter(room, start)]
  expect([one.session.excess(), two.session.excess()]).toEqual([0, 0])

  one.engine.exec(insertText('a'.repeat(200)))
  two.engine.exec(insertText('b'.repeat(200)))
  await expect.poll(() => [one.session.excess(), two.session.excess()].every((excess) => Number(excess) > 0)).toBe(true)

  expect(one.words()).toBe(two.words())
  expect(one.words()).toContain('a'.repeat(200))
  expect(one.words()).toContain('b'.repeat(200))
  expect([one.refused, two.refused]).toEqual([[], []])
  expect(await one.live.flush()).toMatchObject({ stored: false })

  one.engine.exec((state, dispatch) => {
    dispatch?.(state.tr.delete(1000, 2000))
    return true
  })
  await expect.poll(() => two.session.excess()).toBe(0)
  expect(await one.live.flush()).toMatchObject({ stored: true })
  await expect.poll(() => [...one.told, ...two.told].length, { timeout: 15_000 }).toBeGreaterThan(0)
  expect([...one.told, ...two.told].every((value) => bytesIn(value) <= DOCUMENT_BYTES)).toBe(true)
})
