import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, test } from 'vitest'
import { TextField } from './Fields'
import { Popover } from './Popover'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const roots: (() => void)[] = []

afterEach(() => roots.splice(0).forEach((stop) => stop()))

async function draw(part: React.ReactNode) {
  const holder = document.body.appendChild(document.createElement('div'))
  const root = createRoot(holder)
  await act(async () => root.render(part))
  roots.push(() => {
    act(() => root.unmount())
    holder.remove()
  })
  return holder
}

test('a card takes the focus itself, so that no button in it speaks first', async () => {
  const target = document.body.appendChild(document.createElement('span'))
  roots.push(() => target.remove())
  await draw(<Popover target={target} label="Fitting" focus="panel" onOpenChange={() => undefined}><button>Edit</button></Popover>)
  expect(document.activeElement?.getAttribute('role')).toBe('dialog')
  expect(document.activeElement?.getAttribute('aria-label')).toBe('Fitting')
})

test('a line whose hint is its name does not write the name twice, and keeps it for screen readers', async () => {
  const holder = await draw(<><TextField line label="Add title" placeholder="Add title" /><TextField line label="Place" placeholder="Hall 1" /></>)
  expect([...holder.querySelectorAll('label')].map((label) => label.className === 'sr-only')).toEqual([true, false])
})
