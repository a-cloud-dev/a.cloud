import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { expect, test, vi } from 'vitest'
import { Item, List } from '../List'

vi.mock('@inertiajs/react', () => ({ Link: () => null }))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

test('the leading marks of one list take the width of the widest, so titles start on one line', async () => {
  vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(function (this: HTMLElement) {
    return DOMRect.fromRect({ width: (this.textContent ?? '').length * 8 })
  })
  const host = document.createElement('div')
  document.body.append(host)
  const root = createRoot(host)

  await act(async () =>
    root.render(
      <List label="Work">
        <Item leading="WEB-6" title="Ropes" />
        <Item leading="WEB-10" title="Fenders" />
      </List>,
    ),
  )

  expect([...host.querySelectorAll<HTMLElement>('[data-lead]')].map((lead) => lead.style.minWidth)).toEqual(['48px', '48px'])
  await act(async () => root.unmount())
})
