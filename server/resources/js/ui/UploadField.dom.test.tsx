import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, test } from 'vitest'
import { UploadField } from './UploadField'
import type { Uploaded } from './useFieldUploads'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

let remove = () => {}

afterEach(() => remove())

async function field() {
  const waiting = new Map<string, { done: () => void; fail: () => void }>()
  const told: Uploaded[][] = []
  const container = document.createElement('div')
  document.body.append(container)
  const root = createRoot(container)
  remove = () => {
    act(() => root.unmount())
    container.remove()
  }
  const upload = (file: File) => new Promise<string>((resolve, reject) => waiting.set(file.name, { done: () => resolve(`id-${file.name}`), fail: () => reject(new Error('no')) }))
  await act(async () => root.render(<UploadField label="Files" multiple texts={{ choose: 'Choose', failed: 'failed', remove: (name) => `Remove ${name}` }} upload={upload} onChange={(files) => told.push(files)} />))
  const pick = (...names: string[]) =>
    act(async () => {
      const input = container.querySelector('input') ?? document.createElement('input')
      Object.defineProperty(input, 'files', { configurable: true, value: names.map((name) => new File(['x'], name)) })
      input.dispatchEvent(new Event('change', { bubbles: true }))
    })
  const finish = (name: string, how: 'done' | 'fail' = 'done') => act(async () => waiting.get(name)?.[how]())
  const press = (label: string) => act(async () => container.querySelector<HTMLButtonElement>(`button[aria-label="${label}"]`)?.click())
  const names = () => told.map((files) => files.map((file) => file.name))
  return { pick, finish, press, names }
}

describe('a field for several files', () => {
  test('tells the page once, when all files are there', async () => {
    const view = await field()
    await view.pick('a', 'b', 'c')
    await view.finish('a')
    await view.finish('c')
    expect(view.names()).toEqual([])
    await view.finish('b')
    expect(view.names()).toEqual([['a', 'b', 'c']])
  })

  test('tells what arrived when the last one fails', async () => {
    const view = await field()
    await view.pick('a', 'b')
    await view.finish('a')
    await view.finish('b', 'fail')
    expect(view.names()).toEqual([['a']])
  })

  test('says nothing while another is under way, even when one is taken away', async () => {
    const view = await field()
    await view.pick('a', 'b')
    await view.finish('a')
    await view.press('Remove a')
    expect(view.names()).toEqual([])
    await view.finish('b')
    expect(view.names()).toEqual([['b']])
  })
})
