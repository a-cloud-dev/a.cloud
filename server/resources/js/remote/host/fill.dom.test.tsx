import { afterEach, describe, expect, test, vi } from 'vitest'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import type { WireNode } from '@a-cloud/ui/protocol'
import { useAppBar } from '@/ui/hooks/appBar'
import { cleanup, draw } from './testing.dom.tsx'

vi.mock('@inertiajs/react', async (original) => ({ ...(await original<typeof import('@inertiajs/react')>()), Head: () => null }))

afterEach(cleanup)

const content: WireNode = [2, 'Empty', { title: 'The month' }, [], []]

async function frame() {
  let filled = false
  const Probe = () => {
    filled = useAppBar().filled
    return null
  }
  const root = createRoot(document.createElement('div'))
  await act(async () => root.render(<Probe />))
  return { filled: () => filled, stop: () => act(() => root.unmount()) }
}

describe('a page filled by its content', () => {
  test('has no title bar, no lead and no line saying who it is from', async () => {
    const view = await draw([content], {}, { title: 'Calendar', lead: 'All of it', fill: true })

    expect(view.container.querySelector('header')).toBeNull()
    expect(view.container.querySelector('h1.sr-only')?.textContent).toBe('Calendar')
    expect(view.container.querySelector('[data-slot=page-body]')?.textContent).toBe('The month')
    expect(view.container.querySelector('[data-slot="page"]')?.getAttribute('data-fill')).toBe('true')
  })

  test('tells the frame, which keeps the name of the app in view', async () => {
    const bar = await frame()
    await draw([content], {}, { fill: true })

    expect(bar.filled()).toBe(true)
    cleanup()
    expect(bar.filled()).toBe(false)
    await bar.stop()
  })

  test('is otherwise drawn with its title', async () => {
    const view = await draw([content], {}, { title: 'Calendar' })

    expect(view.container.querySelector('h1')?.textContent).toBe('Calendar')
  })
})
