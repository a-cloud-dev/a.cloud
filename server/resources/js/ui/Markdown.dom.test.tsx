import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import { act } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { ASSISTANT, FILES, fromOf } from './dom/crossing'
import { Markdown } from './Markdown'

const visit = vi.hoisted(() => vi.fn())
vi.mock('@inertiajs/react', () => ({ router: { visit } }))

beforeEach(() => {
  visit.mockClear()
  history.replaceState(null, '', '/apps/letters/3')
})
let root: Root | undefined
const cleanup = () => {
  act(() => root?.unmount())
  document.body.replaceChildren()
}
afterEach(cleanup)

const link = (to: string, from: string): HTMLAnchorElement => {
  const place = document.body.appendChild(document.createElement('div'))
  act(() => {
    root = createRoot(place)
    root.render(<Markdown text={`[there](${to})`} from={from} />)
  })
  const anchor = place.querySelector('a')
  if (!anchor) throw new Error('no link')
  return anchor
}
const press = (anchor: HTMLElement, name: 'click' | 'auxclick' = 'click', more: MouseEventInit = {}) => void anchor.dispatchEvent(new MouseEvent(name, { bubbles: true, cancelable: true, ...more }))

test('a link into an app opens here and is known as one of this text, also with a held key or the middle button', () => {
  for (const to of ['/apps/mail?compose=new', `${location.origin}/apps/mail?compose=new`]) {
    const anchor = link(to, ASSISTANT)
    expect([anchor.getAttribute('href'), anchor.getAttribute('target')]).toEqual(['/apps/mail?compose=new', null])
    press(anchor)
    press(anchor, 'click', { metaKey: true })
    press(anchor, 'auxclick', { button: 1 })
    expect(visit.mock.calls).toEqual([['/apps/mail?compose=new'], ['/apps/mail?compose=new'], ['/apps/mail?compose=new']])
    expect(fromOf('/apps/mail?compose=new')).toBe(ASSISTANT)
    visit.mockClear()
    cleanup()
  }
})

test('into the app that is open it leads without its query, for nothing there would hold it', () => {
  press(link('/apps/letters/new?title=x', FILES))
  expect(visit.mock.calls).toEqual([['/apps/letters/new']])
})

test('links open safely and javascript links are dropped', () => {
  const anchor = link('https://example.org/', FILES)
  expect([anchor.getAttribute('target'), anchor.getAttribute('rel')]).toEqual(['_blank', 'noopener noreferrer'])
  cleanup()
  expect(link('javascript:alert(1)', FILES).getAttribute('href')).toBe('')
})
