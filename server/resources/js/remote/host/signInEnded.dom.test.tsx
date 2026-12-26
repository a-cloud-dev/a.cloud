import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import { asksBeforeUnload, beforeUnload } from '@/ui/dom/beforeUnload'
import { signInEnded, watchSignIn } from './signInEnded.ts'

type Visit = { async: boolean; method: string; headers: Record<string, string> }
type Heard = (event: { detail: { visit: Visit } }) => void

const { visit, heard, notify, dismiss } = vi.hoisted(() => ({ visit: vi.fn(), heard: new Map<string, Heard>(), notify: vi.fn(), dismiss: vi.fn() }))

vi.mock('@inertiajs/react', async (original) => ({
  ...(await original<typeof import('@inertiajs/react')>()),
  router: {
    visit,
    on: (name: string, listener: Heard) => {
      heard.set(name, listener)
      return () => heard.delete(name)
    },
  },
}))
vi.mock('@/ui/dom/snackbar', () => ({ notify, dismissSnackbar: dismiss }))

let stop = () => {}

beforeEach(() => (stop = watchSignIn()))
afterEach(() => {
  stop()
  document.body.replaceChildren()
  vi.clearAllMocks()
})

function type(words: string): HTMLInputElement {
  const field = document.createElement('input')
  document.body.append(field)
  field.value = words
  field.dispatchEvent(new Event('input', { bubbles: true }))
  return field
}

const starts = (method: string, async: boolean): Visit => {
  const started = { async, method, headers: {} }
  heard.get('before')?.({ detail: { visit: started } })
  return started
}

test('a page that holds nothing leads to the sign-in', () => {
  signInEnded()

  expect(visit).toHaveBeenCalledWith(location.href, { replace: true })
  expect(notify).not.toHaveBeenCalled()
})

test('a page with typed words stays however long ago they were typed, and says so once', () => {
  type('fog at the pier').blur()

  signInEnded()
  signInEnded()

  expect(visit).not.toHaveBeenCalled()
  expect(notify).toHaveBeenCalledTimes(1)
  expect(notify.mock.calls[0]?.[0]).toBe('You are signed out')
})

test('a field that was emptied or left the page holds nothing', () => {
  type('')
  type('gone').remove()

  signInEnded()

  expect(visit).toHaveBeenCalledTimes(1)
})

test('whatever asks before the page is closed keeps it too', () => {
  const release = beforeUnload(() => true)
  signInEnded()
  expect(visit).not.toHaveBeenCalled()

  release()
  expect(asksBeforeUnload()).toBe(false)
})

test('the notice goes after the next answer of a signed-in server', () => {
  type('fog')
  signInEnded()

  heard.get('success')?.({ detail: { visit: starts('get', true) } })

  expect(dismiss).toHaveBeenCalledWith('signed-out')
})

test('only what the page loads by itself asks to be refused instead of led away', () => {
  expect(starts('get', true).headers).toEqual({ 'X-Page-Reload': 'on' })
  expect(starts('get', false).headers).toEqual({})
  expect(starts('post', true).headers).toEqual({})
})
