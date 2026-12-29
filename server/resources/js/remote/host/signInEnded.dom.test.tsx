import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import { asksBeforeUnload, beforeUnload } from '@/ui/dom/beforeUnload'
import { noticeSignOut } from '@/http/signedOut'
import { watchSignIn } from './signInEnded.ts'

type Visit = { async: boolean; method: string; headers: Record<string, string> }
type Shown = { component: string; props: { me: object | null } }
type Heard = (event: { detail: { visit?: Visit; page?: Shown } }) => void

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
vi.mock('@/ui/dom/snackbar', () => ({ notify, notifyError: vi.fn(), dismissSnackbar: dismiss }))

let stop = () => {}

const open = (component: string, me: object | null = {}) => heard.get('navigate')?.({ detail: { page: { component, props: { me } } } })
const signInEnded = () => noticeSignOut(401)

beforeEach(() => {
  stop = watchSignIn()
  open('files/Folder')
})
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

  expect(visit).toHaveBeenCalledWith(location.href, { replace: true, preserveState: true, preserveScroll: true })
  expect(notify).not.toHaveBeenCalled()
})

test('a page with typed words stays however long ago they were typed, and says so in one notice', () => {
  type('fog at the pier').blur()

  signInEnded()
  signInEnded()

  expect(visit).not.toHaveBeenCalled()
  expect(notify.mock.calls[0]?.[0]).toBe('You are signed out. Sign in on a new tab and try again. What you wrote here stays.')
  expect(notify.mock.calls.map(([, options]) => options.id)).toEqual(['signed-out', 'signed-out'])
})

test('a refusal for another reason, a page of the sign-in and a guest hear nothing', () => {
  type('fog')
  noticeSignOut(403)
  open('auth/Login')
  signInEnded()
  open('public/Share', null)
  signInEnded()

  expect(visit).not.toHaveBeenCalled()
  expect(notify).not.toHaveBeenCalled()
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

  heard.get('success')?.({ detail: {} })

  expect(dismiss).toHaveBeenCalledWith('signed-out')
})

test('only what the page loads by itself asks to be refused instead of led away', () => {
  expect(starts('get', true).headers).toEqual({ 'X-Page-Reload': '1' })
  expect(starts('get', false).headers).toEqual({})
  expect(starts('post', true).headers).toEqual({})
})

test('two loads of one page never look the same, because WebKit gives the second the answer of the first', () => {
  expect(starts('get', true).headers).not.toEqual(starts('get', true).headers)
})
