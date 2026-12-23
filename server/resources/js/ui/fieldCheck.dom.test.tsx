import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, test, vi } from 'vitest'
import { FieldLabels } from './fieldLabels'
import { TextareaField, TextField } from './Fields'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const roots: (() => void)[] = []

afterEach(() => roots.splice(0).forEach((stop) => stop()))

const labels = { show: 'Show', hide: 'Hide', check: (reason: string, limit?: string) => `${reason} ${limit ?? ''}`.trim() }

async function form() {
  const holder = document.body.appendChild(document.createElement('div'))
  const root = createRoot(holder)
  const sent = vi.fn()
  await act(async () =>
    root.render(
      <FieldLabels value={labels}>
        <form
          onSubmit={(event) => {
            event.preventDefault()
            sent()
          }}
        >
          <TextField label="Name" required />
          <TextField label="Count" type="number" min={2} defaultValue="1" />
          <TextField label="Address" type="email" defaultValue="nobody" />
          <TextareaField label="Notes" required />
        </form>
      </FieldLabels>,
    ),
  )
  roots.push(() => {
    act(() => root.unmount())
    holder.remove()
  })
  const submit = () => act(async () => holder.querySelector('form')?.requestSubmit())
  const messages = () => [...holder.querySelectorAll('[role="alert"]')].map((alert) => alert.textContent)
  return { holder, sent, submit, messages }
}

test('a form says below each field what is wrong, in the words of the app, and goes to the first', async () => {
  const view = await form()

  await view.submit()

  expect(view.sent).not.toHaveBeenCalled()
  expect(view.messages()).toEqual(['required', 'min 2', 'email', 'required'])
  expect(document.activeElement).toBe(view.holder.querySelector('input'))
  expect(view.holder.querySelector('input')?.getAttribute('aria-invalid')).toBe('true')
})

test('the message goes as soon as the field is typed in', async () => {
  const view = await form()
  await view.submit()
  const name = view.holder.querySelector('input')

  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(name, 'Ada')
    name?.dispatchEvent(new Event('input', { bubbles: true }))
  })

  expect(view.messages()).toEqual(['min 2', 'email', 'required'])
})

test('the browser is kept from showing its own bubble', async () => {
  const view = await form()
  const event = new Event('invalid', { cancelable: true })

  await act(async () => void view.holder.querySelector('input')?.dispatchEvent(event))

  expect(event.defaultPrevented).toBe(true)
})
