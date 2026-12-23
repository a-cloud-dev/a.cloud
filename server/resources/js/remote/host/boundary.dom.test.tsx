import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, test, vi } from 'vitest'
import type { TreeNode } from '@a-cloud/ui/check'
import { later } from '@/ui/timers'
import { RemoteNode } from './RemoteNode.tsx'
import { createSession, type Session } from './session.ts'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const plugin = { id: 'notes', name: 'Notes', icon: 'note' as const, nav: [], bundle: '/x.js', digest: 'x' }
const calendar = (timeZone: string): TreeNode => ({ id: 3, type: 'Calendar', props: { label: 'Tides', view: 'week', date: '2026-06-17', entries: [], timeZone }, events: [], children: [] })

let unmount = () => {}
afterEach(() => {
  unmount()
  vi.restoreAllMocks()
})

describe('an element that fails while it is drawn', () => {
  test('says so in its place and leaves the rest of the page usable', async () => {
    const logged = vi.spyOn(console, 'error').mockImplementation(() => undefined)
    const nodes = new Map<number, TreeNode>([
      [1, { id: 1, type: 'Stack', props: {}, events: [], children: [2, 3] }],
      [2, { id: 2, type: 'Button', props: {}, events: ['press'], children: ['Stays'] }],
      [3, calendar('Mars/Olympus')],
    ])
    const pressed: string[] = []
    const session: Session = { ...createSession(plugin), node: (id) => nodes.get(id), emit: (_, name) => pressed.push(name) }
    const container = document.body.appendChild(document.createElement('div'))
    const root = createRoot(container)
    unmount = () => {
      act(() => root.unmount())
      container.remove()
    }
    await act(async () => root.render(<RemoteNode session={session} id={1} />))
    for (let round = 0; round < 200 && !container.querySelector('[role="alert"]'); round += 1) await act(async () => new Promise<void>((resolve) => later(resolve, 50)))

    expect(container.querySelector('[role="alert"]')?.textContent).toContain('Load again')
    const stays = [...container.querySelectorAll('button')].find((button) => button.textContent === 'Stays')
    await act(async () => void stays?.click())
    expect(pressed).toEqual(['press'])
    expect(logged).toHaveBeenCalled()
  })
})
