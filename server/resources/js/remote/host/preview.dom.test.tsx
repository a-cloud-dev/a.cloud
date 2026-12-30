import { act } from 'react'
import { afterEach, describe, expect, test } from 'vitest'
import type { WireNode } from '@a-cloud/ui/protocol'
import { cleanup, draw } from './testing.dom.tsx'

afterEach(cleanup)

const list = (props: object, item: object, events: string[] = []): WireNode[] => [
  [2, 'List', { label: 'Recent', ...props }, [], [3]],
  [3, 'ListItem', { title: 'Plan.docx', to: '/edit/41', leading: [{ kind: 'preview', file: '41', version: 'a/1' }], ...item }, events, []],
]
const picture = () => document.querySelector('[data-slot="thumbnail"]')
const kind = () => document.querySelector('[data-kind]')?.getAttribute('data-kind')
const fail = () => act(async () => void picture()?.dispatchEvent(new Event('error')))

describe('the picture of a file', () => {
  test('is the sign of a text or a sheet in a row, where nobody could read a page', async () => {
    await draw(list({}, {}))
    expect([picture(), kind()]).toEqual([null, 'doc'])
  })

  test('comes from where Files gets it, when it is in sight', async () => {
    await draw(list({}, { title: 'Quay.jpg' }))
    expect([picture()?.getAttribute('src'), picture()?.getAttribute('loading')]).toEqual(['/files/41/thumbnail?size=256&v=a%2F1', 'lazy'])
  })

  test.each([[{}], [{ tiles: true }]])('is the icon of the type when there is none, %o', async (props) => {
    await draw(list(props, {}))
    await fail()
    expect([picture(), kind()]).toEqual([null, 'doc'])
  })

  test('knows the type by the name when the title does not say it', async () => {
    await draw(list({}, { title: 'Plan', leading: [{ kind: 'preview', file: '41', version: 'a1', name: 'Plan.xlsx' }] }))
    await fail()
    expect(kind()).toBe('sheet')
  })

  test('stands on a tile that is one link, with its actions beside it and not in it', async () => {
    const { sent } = await draw(list({ tiles: true }, { trailing: [{ kind: 'text', text: 'today' }], actions: [{ id: 'pin', icon: 'pin', label: 'Pin' }] }, ['action']))
    const link = document.querySelector('ul[aria-label="Recent"] > li > a')
    expect([link?.getAttribute('href'), link?.textContent, link?.querySelector('button')]).toEqual(['/apps/notes/edit/41', 'Plan.docxtoday', null])
    await act(async () => void document.querySelector('button')?.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, button: 0 })))
    await act(async () => document.querySelector<HTMLElement>('[role="menuitem"]')?.click())
    expect(sent).toEqual([['action', 'pin']])
  })
})

test.each([
  [undefined, 'truncate'],
  [2, 'line-clamp-2'],
])('the description of a tile takes the lines asked for, %s', async (lines, look) => {
  await draw(list({ tiles: true }, { description: 'What the harbour asked for in June and what came of it', lines }, []))

  expect([...document.querySelectorAll('span')].find((one) => one.children.length === 0 && one.textContent?.startsWith('What the harbour'))?.className).toContain(look)
})
