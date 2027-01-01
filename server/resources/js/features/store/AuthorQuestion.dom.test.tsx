import { router } from '@inertiajs/react'
import { act } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import type { AppAuthorQuestionView } from '@/types/api'
import { AuthorQuestion } from './AuthorQuestion'
import { Origin } from './Origin'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

let root: Root

beforeEach(() => {
  const container = document.createElement('div')
  document.body.append(container)
  root = createRoot(container)
})

afterEach(async () => {
  await act(async () => root.unmount())
  document.body.replaceChildren()
  vi.restoreAllMocks()
})

const question: AppAuthorQuestionView = { source: 'App Store', oldKey: '12'.repeat(32), newKey: '0123456789abcdef'.repeat(4), isDeclined: false }
const button = (label: string) => [...document.querySelectorAll('button')].find((one) => one.textContent === label)
const press = (label: string) => act(async () => button(label)?.click())
const show = (asked: AppAuthorQuestionView | null) => act(async () => root.render(<AuthorQuestion id="tides" name="Tides" question={asked} />))

test('a new key is accepted only after a second look and shows no key unasked', async () => {
  const post = vi.spyOn(router, 'post').mockImplementation(() => undefined)
  await show(question)
  expect(document.body.textContent).toContain('App Store')
  expect(document.body.textContent).not.toContain('0123')

  await press('Accept the new key')
  expect(post).not.toHaveBeenCalled()
  await press('Accept')

  expect(post).toHaveBeenCalledWith('/admin/apps/tides/author', { oldKey: question.oldKey, newKey: question.newKey, accepts: true }, expect.anything())
})

test('the folded details show both keys in short, also after the old one was kept', async () => {
  await show(question)
  await press('Details')
  const shown = () => [...document.querySelectorAll('dt, dd')].map((cell) => cell.textContent)
  const both = ['Old key', '1212 1212 1212 1212', 'New key', '0123 4567 89ab cdef']
  expect(shown()).toEqual(both)

  const writeText = vi.spyOn(navigator.clipboard, 'writeText').mockResolvedValue()
  await act(async () => document.querySelector<HTMLButtonElement>('button[aria-label="Copy the new key"]')?.click())
  expect(writeText).toHaveBeenCalledWith(question.newKey)

  await show({ ...question, isDeclined: true })
  expect(shown()).toEqual(both)
})

test('keeping the old key is one press and can be changed later', async () => {
  const post = vi.spyOn(router, 'post').mockImplementation(() => undefined)
  await show(question)
  await press('Keep the old key')
  expect(post).toHaveBeenCalledWith('/admin/apps/tides/author', { oldKey: question.oldKey, newKey: question.newKey, accepts: false }, expect.anything())

  await show({ ...question, isDeclined: true })
  expect(document.querySelector('[role=alert]')).toBeNull()
  expect(button('Keep the old key')).toBeUndefined()
  expect(button('Accept the new key')).toBeDefined()
})

test('an app says who wrote it and where it came from, as far as that is known', async () => {
  await act(async () => root.render(<Origin publisher="Ada Meer" source="App Store" />))
  expect(document.body.textContent).toBe('by Ada Meer · from App Store')
  await act(async () => root.render(<Origin publisher="" source="App Store" />))
  expect(document.body.textContent).toBe('from App Store')
  await act(async () => root.render(<Origin publisher="" source={null} />))
  expect(document.body.textContent).toBe('')
})
