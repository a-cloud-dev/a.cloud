import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, test, vi } from 'vitest'
import { BarRow } from './BarRow'
import { FileAction } from './FileAction'
import { createFileState, type BarAction } from './state'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const BUTTON_PX = 40

let end = () => {}
afterEach(() => {
  end()
  vi.restoreAllMocks()
})

const start: BarAction[] = [{ id: 'today', label: 'Today', variant: 'outlined' }]
const actions: BarAction[] = [
  { id: 'undo', label: 'Undo', icon: 'undo' },
  { id: 'redo', label: 'Redo', icon: 'redo' },
  { id: 'view', label: 'Week', items: [{ id: 'day', label: 'Day' }] },
]

async function shown(buttons: number): Promise<(string | null)[]> {
  vi.spyOn(HTMLElement.prototype, 'clientWidth', 'get').mockReturnValue(buttons * BUTTON_PX)
  vi.spyOn(HTMLElement.prototype, 'scrollWidth', 'get').mockImplementation(function (this: HTMLElement) {
    return this.querySelectorAll('button').length * BUTTON_PX
  })
  const holder = document.body.appendChild(document.createElement('div'))
  const root = createRoot(holder)
  end = () => {
    act(() => root.unmount())
    holder.remove()
  }
  const target = { state: createFileState(), press: () => undefined }
  await act(async () => root.render(<BarRow of="page" target={target} start={start} end={actions} content="" phone={false} lead={null} name={() => null} field={null} lens={null} rest={[]}>{null}</BarRow>))
  return [...holder.querySelectorAll('button')].map((button) => button.getAttribute('aria-label') ?? button.textContent)
}

test.each([
  [4, ['Today', 'Undo', 'Redo', 'Week']],
  [3, ['Today', 'Week', 'More']],
  [2, ['Today', 'More']],
  [1, ['More']],
])('with room for %i buttons, signs leave before words and the ones at the start stay longest', async (room, left) => {
  expect(await shown(room)).toEqual(left)
})

test('on a page the name of the app and the word of the main action go before the words of its buttons', async () => {
  const create: BarAction = { id: 'create', label: 'New', icon: 'plus', main: true, variant: 'filled' }
  let isShort = false
  vi.spyOn(HTMLElement.prototype, 'clientWidth', 'get').mockReturnValue(100)
  vi.spyOn(HTMLElement.prototype, 'scrollWidth', 'get').mockImplementation(function (this: HTMLElement) {
    return this.textContent?.includes('App') || this.textContent?.includes('New') ? 200 : 100
  })
  const holder = document.body.appendChild(document.createElement('div'))
  const root = createRoot(holder)
  end = () => {
    act(() => root.unmount())
    holder.remove()
  }
  const lead = ({ short }: { short: boolean }) => {
    isShort = short
    return short ? null : <span>App</span>
  }
  const target = { state: createFileState(), press: () => undefined }
  await act(async () => root.render(<BarRow of="page" target={target} start={start} end={[...actions, create]} content="" phone={false} keepsMain lead={lead} name={() => null} field={null} lens={null} rest={[]}>{null}</BarRow>))
  expect(isShort).toBe(true)
  expect([...holder.querySelectorAll('button')].map((button) => button.getAttribute('aria-label') ?? button.textContent)).toEqual(['Today', 'Week', 'New', 'More'])
})

test('on a phone the first sign at the start of a file stays within reach', async () => {
  const signs: BarAction[] = [{ id: 'undo', label: 'Undo', icon: 'undo' }, { id: 'redo', label: 'Redo', icon: 'redo' }]
  const holder = document.body.appendChild(document.createElement('div'))
  const root = createRoot(holder)
  end = () => {
    act(() => root.unmount())
    holder.remove()
  }
  const target = { state: createFileState(), press: () => undefined }
  const draw = (of: 'file' | 'page') => act(async () => root.render(<BarRow of={of} target={target} start={signs} end={[]} content="" phone lead={null} name={() => null} field={null} lens={null} rest={[]}>{null}</BarRow>))
  const names = () => [...holder.querySelectorAll('button')].map((button) => button.getAttribute('aria-label'))

  await draw('file')
  expect(names()).toEqual(['Undo', 'More'])
  await draw('page')
  expect(names()).toEqual(['More'])
})

test('only a word that opens a choice has the arrow', async () => {
  await shown(4)
  const signs = [...document.querySelectorAll('button')].filter((button) => button.textContent !== '').map((button) => [button.textContent, button.querySelectorAll('svg').length])
  expect(signs).toEqual([['Today', 0], ['Week', 1]])
})

test('the sign of a main action that lost its word has the colour of its ground, not that of the quiet buttons', async () => {
  const share: BarAction = { id: 'share', label: 'Share', icon: 'share', main: true }
  const holder = document.body.appendChild(document.createElement('div'))
  const root = createRoot(holder)
  end = () => {
    act(() => root.unmount())
    holder.remove()
  }
  const target = { state: createFileState(), press: () => undefined }
  await act(async () => root.render(<FileAction target={target} action={share} solid />))
  const classes = [...(holder.querySelector('button')?.classList ?? [])]
  expect(classes).toContain('text-primary-foreground')
  expect(classes.filter((name) => name.startsWith('[&_svg]:text-'))).toEqual(['[&_svg]:text-current'])
})
