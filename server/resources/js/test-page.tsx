import { act, type ReactElement } from 'react'
import { createRoot } from 'react-dom/client'
import { http, router } from '@inertiajs/react'
import { HttpResponseError, type HttpRequestConfig, type Page } from '@inertiajs/core'
import { onTestFinished } from 'vitest'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

type Answer = { status: number; data: string; headers?: Record<string, string> }

export function answerWith(answer: (request: HttpRequestConfig) => Answer): HttpRequestConfig[] {
  const seen: HttpRequestConfig[] = []
  const before = http.getClient()
  http.setClient({
    request: async (config) => {
      seen.push(config)
      const response = { headers: {}, ...answer(config) }
      if (response.status >= 400) throw new HttpResponseError(`HTTP ${response.status}`, response, config.url)
      return response
    },
  })
  onTestFinished(() => http.setClient(before))
  return seen
}

export async function draw(element: ReactElement): Promise<HTMLElement> {
  const holder = document.body.appendChild(document.createElement('main'))
  const root = createRoot(holder)
  onTestFinished(() => {
    act(() => root.unmount())
    holder.remove()
  })
  await act(async () => root.render(element))
  return holder
}

export function field(label: string): HTMLInputElement {
  const found = [...document.querySelectorAll('label')].find((one) => one.textContent === label)
  const input = document.getElementById(found?.htmlFor ?? '')
  if (input instanceof HTMLInputElement) return input
  throw new Error(`No field is called ${label}`)
}

export function control(name: string): HTMLElement {
  const found = [...document.querySelectorAll<HTMLElement>('button, [role="switch"], [role="menuitemradio"], [role="menuitem"]')].find((one) => (one.getAttribute('aria-label') ?? one.textContent) === name)
  if (found) return found
  throw new Error(`No control is called ${name}`)
}

export async function type(label: string, value: string): Promise<void> {
  const input = field(label)
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(input, value)
    input.dispatchEvent(new Event('input', { bubbles: true }))
  })
}

export const press = (name: string) => act(async () => control(name).click())

export async function choose(label: string, option: string): Promise<void> {
  const button = [...document.querySelectorAll('button')].find((one) => one.getAttribute('aria-label')?.startsWith(label))
  await act(async () => {
    button?.focus()
    button?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }))
  })
  await press(option)
}

const PAGE = { component: 'Test', url: '/', version: null, props: { errors: {} }, flash: {}, rememberedState: {}, rescuedProps: [] }

export function startPage(): void {
  router.init({ initialPage: PAGE, resolveComponent: async () => null, swapComponent: async () => undefined })
}

export const answerErrors = (errors: Record<string, string>) => ({ status: 200, headers: { 'x-inertia': 'true' }, data: JSON.stringify({ ...PAGE, props: { errors } }) })

export const answerFlash = (flash: Page['flash']) => ({ ...answerErrors({}), data: JSON.stringify({ ...PAGE, flash }) })
