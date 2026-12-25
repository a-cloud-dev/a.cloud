import { afterEach, describe, expect, test, vi } from 'vitest'

const read = () => Reflect.get(globalThis, '__webpack_nonce__')

afterEach(() => {
  vi.unstubAllGlobals()
  vi.resetModules()
  Reflect.deleteProperty(globalThis, '__webpack_nonce__')
})

async function loadWith(content: string | null) {
  vi.stubGlobal('document', { querySelector: () => (content === null ? null : { content }) })
  return import('./csp')
}

describe('csp nonce', () => {
  test('exposes the page nonce to libraries that inject style elements, such as the Radix scroll lock', async () => {
    const { cspNonce } = await loadWith('abc123')
    expect(cspNonce).toBe('abc123')
    expect(read()).toBe('abc123')
  })

  test('leaves the library nonce empty when the page has none', async () => {
    const { cspNonce } = await loadWith(null)
    expect(cspNonce).toBeUndefined()
    expect(read()).toBeUndefined()
  })
})
