import { act } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import { MailBody, type MailContent } from './MailBody'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const texts = { hidden: 'Pictures hidden', show: 'Show', always: 'Always', cut: 'Cut', quoted: 'Quoted', loading: 'Loading', failed: 'Failed' }

const content = (showsPictures: boolean): MailContent => ({
  blocks: [{ kind: 'paragraph', spans: [{ text: showsPictures ? 'with pictures' : 'without' }] }],
  remotePictures: 1,
  showsPictures,
  sender: 'news@example.org',
  isCut: false,
})

let container: HTMLDivElement
let root: Root

beforeEach(() => {
  container = document.createElement('div')
  document.body.append(container)
  root = createRoot(container)
})

afterEach(async () => {
  await act(async () => root.unmount())
  document.body.replaceChildren()
})

test('pictures are asked for only after the person allows them', async () => {
  const allow = vi.fn(() => Promise.resolve(content(true)))
  await act(async () => root.render(<MailBody message="1" load={() => Promise.resolve(content(false))} allow={allow} texts={texts} />))
  expect(container.textContent).toContain('without')
  expect(allow).not.toHaveBeenCalled()
  const always = [...container.querySelectorAll('button')].find((button) => button.textContent === 'Always')
  await act(async () => always?.click())
  expect(allow).toHaveBeenCalledWith(true)
  expect(container.textContent).toContain('with pictures')
})

test('a message that cannot be read says so', async () => {
  await act(async () => root.render(<MailBody message="2" load={() => Promise.reject(new Error('gone'))} allow={() => Promise.resolve(content(true))} texts={texts} />))
  expect(container.querySelector('[role="alert"]')?.textContent).toBe('Failed')
})

test('line breaks of a message stay breaks in paragraphs, headings and list entries', async () => {
  const spans = [{ text: 'Boat House\nHarbour Road 4' }]
  const blocks = [{ kind: 'paragraph', spans }, { kind: 'heading', level: 2, spans }, { kind: 'item', marker: '-', spans }]
  await act(async () => root.render(<MailBody message="3" load={() => Promise.resolve({ ...content(true), blocks })} allow={() => Promise.resolve(content(true))} texts={texts} />))
  const lines = [...container.querySelectorAll('span')].filter((span) => span.textContent === spans[0]?.text)
  expect(lines.length).toBeGreaterThanOrEqual(3)
  expect(lines.filter((span) => span.closest('.whitespace-pre-line') === null)).toEqual([])
})
