import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, test, vi } from 'vitest'
import { NamedByFrame } from './named.ts'
import { From } from './header.tsx'

const roots: (() => void)[] = []

afterEach(() => {
  roots.splice(0).forEach((stop) => stop())
  vi.unstubAllGlobals()
})

const shown = async (named: boolean) => {
  const holder = document.createElement('div')
  const root = createRoot(holder)
  await act(async () =>
    root.render(
      <NamedByFrame value={named}>
        <From name="Notes" />
      </NamedByFrame>,
    ),
  )
  roots.push(() => act(() => root.unmount()))
  return holder.textContent
}

describe('who a page comes from', () => {
  test('is said wherever nothing around it names the plugin', async () => {
    expect(await shown(false)).toContain('Notes')
  })

  test('is left to the top bar on the plugin its own page', async () => {
    expect(await shown(true)).toBe('')
  })
})
