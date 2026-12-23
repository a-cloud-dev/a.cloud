import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { applyCommit, emptyTree } from '@a-cloud/ui/check'
import type { Json, WireNode } from '@a-cloud/ui/protocol'
import { RemoteNode } from './RemoteNode.tsx'
import { createSession, type Session } from './session.ts'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const plugin = { id: 'notes', name: 'Notes', icon: 'note' as const, nav: [], bundle: '/apps/notes/bundle/x.js', digest: 'x' }

let unmount = () => {}

export const cleanup = () => {
  unmount()
  unmount = () => {}
}

export async function draw(wires: WireNode[], files: Record<string, string> = {}, page?: object) {
  let tree = applyCommit(emptyTree, { nodes: [[1, 'Page', { title: 'x', ...page }, [], [2]], ...wires], roots: [1] }, () => true)
  const listeners = new Set<() => void>()
  const sent: [string, Json][] = []
  const real = createSession(plugin)
  let visiting = false
  let shownFiles = files
  const session: Session = {
    ...real,
    state: () => ({ ...real.state(), visiting }),
    node: (id) => tree.nodes.get(id),
    link: (path) => `/apps/notes${path}`,
    sequence: () => sent.length,
    pageFiles: () => shownFiles,
    subscribe: (listener) => {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
    emit: (_node, name, detail) => sent.push([name, detail]),
  }
  const container = globalThis.document.createElement('div')
  globalThis.document.body.append(container)
  const root = createRoot(container)
  await act(async () => root.render(<RemoteNode session={session} id={page ? 1 : 2} />))
  unmount = () => {
    act(() => root.unmount())
    container.remove()
  }
  const update = (wire: WireNode) =>
    act(() => {
      tree = applyCommit(tree, { nodes: [wire], roots: [1] }, () => true)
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
  return { container, sent, update, show, session: { setVisiting } }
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
