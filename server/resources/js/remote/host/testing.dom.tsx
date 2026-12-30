import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { applyCommit, emptyTree } from '@a-cloud/ui/check'
import type { Json, WireNode } from '@a-cloud/ui/protocol'
import { later } from '@/ui/timers'
import { TestBar } from './testBar.tsx'
import { Navigation } from './navigation.tsx'
import { RemoteNode } from './RemoteNode.tsx'
import { createMoves } from './moves.ts'
import { useTree } from './part.ts'
import { createSession, type Session } from './session.ts'
import { Dock } from '@/ui/Dock'
import { windowIds } from './kept.ts'
import { prepareLateParts } from './lateParts.ts'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const plugin = { id: 'notes', name: 'Notes', icon: 'note' as const, nav: [], bundle: '/apps/notes/bundle/x.js', digest: 'x' }

let unmount = () => {}

export const cleanup = () => {
  unmount()
  unmount = () => {}
}

function Docked({ session }: { session: Session }) {
  const tree = useTree(session)
  const ids = windowIds(tree)
  if (ids.length === 0) return null
  return (
    <Dock>
      {ids.map((id) => (
        <RemoteNode key={id} session={session} id={id} />
      ))}
    </Dock>
  )
}

export async function draw(wires: WireNode[], files: Record<string, string> = {}, page?: object, children: number[] = [2], events: string[] = []) {
  await prepareLateParts()
  const roots = [1, ...wires.filter(([, type]) => type === 'Windows').map(([id]) => id)]
  let tree = applyCommit(emptyTree, { nodes: [[1, 'Page', { title: 'x', ...page }, events, children], ...wires], roots }, () => true)
  const listeners = new Set<() => void>()
  const sent: [string, Json][] = []
  const real = createSession(plugin)
  let visiting = false
  let shownFiles = files
  let acked = 0
  let running = 0
  const emit = (_node: number, name: string, detail: Json) => sent.push([name, detail])
  const subscribe = (listener: () => void) => {
    listeners.add(listener)
    return () => listeners.delete(listener)
  }
  const session: Session = {
    ...real,
    state: () => ({ ...real.state(), tree, ack: acked, visiting }),
    moves: createMoves({ emit, subscribe, answered: () => acked, running: () => running }),
    node: (id) => tree.nodes.get(id),
    sequence: () => sent.length,
    acts: () => sent.filter(([name]) => name !== 'close').length,
    pageFiles: () => shownFiles,
    subscribe,
    emit,
  }
  const container = globalThis.document.createElement('div')
  globalThis.document.body.append(container)
  const root = createRoot(container)
  await act(async () =>
    root.render(
      <>
        <RemoteNode session={session} id={page ? 1 : 2} />
        <Navigation session={session} />
        <TestBar />
        <Docked session={session} />
      </>,
    ),
  )
  unmount = () => {
    act(() => root.unmount())
    container.remove()
  }
  const update = (...wires: WireNode[]) =>
    act(() => {
      tree = applyCommit(tree, { nodes: wires, roots }, () => true)
      listeners.forEach((listener) => listener())
    })
  const setVisiting = (next: boolean) => {
    visiting = next
    listeners.forEach((listener) => listener())
  }
  const show = (next: Record<string, string>) =>
    act(() => {
      shownFiles = next
      listeners.forEach((listener) => listener())
    })
  const answer = async (errors?: Record<string, string>) => {
    running = 0
    if (errors) session.moves.failed(errors)
    for (let round = 0; round < 3; round += 1) {
      await act(async () => {
        acked = sent.length
        listeners.forEach((listener) => listener())
        await new Promise<void>((resolve) => later(resolve, 40))
      })
    }
  }
  const ask = () => {
    running += 1
  }
  return { container, sent, update, show, answer, ask, session: { setVisiting, begun: session.begun } }
}

export const click = (target: Element | null | undefined) => {
  if (!target) throw new Error('nothing to click')
  return act(async () => void target.dispatchEvent(new MouseEvent('click', { bubbles: true })))
}

export const typeIn = (target: Element | null | undefined, value: string) => {
  if (!(target instanceof HTMLInputElement)) throw new Error('no input')
  return act(async () => {
    target.focus()
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(target, value)
    target.dispatchEvent(new Event('input', { bubbles: true }))
  })
}
