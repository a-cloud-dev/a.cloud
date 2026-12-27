import { act, useRef } from 'react'
import { expect, test, vi } from 'vitest'
import { draw, press, startPage } from '@/test-page'
import type { DialogAsked, MenuAsked } from '../surface/protocol.ts'
import { useSurfaceAsking, type Ask } from './surfaceAsk.tsx'

const twice: DialogAsked = { t: 'dialog', id: 1, title: 'Page', confirm: 'Apply', tabs: [{ title: 'Paper', fields: { top: { kind: 'text', label: 'Top' } } }, { title: 'Margins', fields: { top: { kind: 'text', label: 'Top' } } }] }
const reach = { clickArrived: async () => undefined }

async function surface() {
  startPage()
  const asking: { ask?: Ask } = {}
  function Surface() {
    const frame = useRef<HTMLIFrameElement>(null)
    const { ask, shown } = useSurfaceAsking(frame, 'Easel')
    return (
      <>
        <iframe ref={frame} title="Drawing" />
        <button type="button" onClick={() => (asking.ask = ask)}>
          Ready
        </button>
        {shown}
      </>
    )
  }
  await draw(<Surface />)
  await press('Ready')
  return async (asked: DialogAsked | MenuAsked) => asking.ask?.(asked, reach)
}

test('the same key twice is refused with its name and opens nothing', async () => {
  const ask = await surface()

  await expect(ask(twice)).rejects.toThrow('more than one field of this dialog is called top')
  expect(document.querySelector('[role="dialog"]')).toBeNull()
})

test('the dialog is loaded with the first question and answers the surface', async () => {
  const ask = await surface()

  const answered = ask({ t: 'dialog', id: 1, title: 'New', confirm: 'Save', fields: { title: { kind: 'text', label: 'Title', value: 'Tea' } } })
  await vi.waitFor(async () => {
    await act(async () => undefined)
    expect(document.body.textContent).toContain('From Easel')
  })
  await press('Save')

  await expect(answered).resolves.toEqual({ values: { title: 'Tea' }, changed: [] })
})

test('an entry of a menu shows the key that does the same', async () => {
  const ask = await surface()

  void ask({ t: 'menu', id: 1, anchor: { x: 1, y: 1, width: 0, height: 0 }, keyboard: false, label: 'Message', entries: [{ id: 'reply', label: 'Reply', keys: 'r' }, { id: 'copy', label: 'Copy', keys: 'mod+c' }, { id: 'pin', label: 'Pin' }] })
  await vi.waitFor(async () => {
    await act(async () => undefined)
    expect([...document.querySelectorAll('[role="menuitem"]')].map((item) => [item.textContent, item.querySelector('kbd')?.textContent])).toEqual([['ReplyR', 'R'], ['CopyCtrl+C', 'Ctrl+C'], ['Pin', undefined]])
  })
})
