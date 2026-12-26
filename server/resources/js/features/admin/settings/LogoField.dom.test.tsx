import { act } from 'react'
import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import { draw, startPage } from '@/test-page'
import { LogoField } from './LogoField'

const waiting: (() => void)[] = []

class RefusingRequest {
  upload = {}
  status = 422
  statusText = ''
  responseText = '{"code":"invalid","message":""}'
  onload = () => undefined
  open() {}
  setRequestHeader() {}
  send() {
    waiting.push(() => this.onload())
  }
}

beforeEach(startPage)
afterEach(() => vi.unstubAllGlobals())

test('a refused logo says what is allowed, and the button waits only while it is sent', async () => {
  vi.stubGlobal('XMLHttpRequest', RefusingRequest)
  const page = await draw(<LogoField version={null} />)
  const input = page.querySelector<HTMLInputElement>('input[type="file"]')
  const isOff = () => page.querySelector('button')?.hasAttribute('disabled')
  Object.defineProperty(input, 'files', { value: [new File(['x'], 'logo.png', { type: 'image/png' })] })
  await act(async () => void input?.dispatchEvent(new Event('change', { bubbles: true })))
  expect(isOff()).toBe(true)
  await act(async () => waiting.splice(0).forEach((answer) => answer()))

  expect(isOff()).toBe(false)
  expect(page.textContent).toContain('smaller than 256 KB')
})
