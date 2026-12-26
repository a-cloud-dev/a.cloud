import { useSyncExternalStore, type ReactNode } from 'react'
import type { TreeNode } from '@a-cloud/ui/check'
import type { Json } from '@a-cloud/ui/protocol'
import type { Session } from './session.ts'
import { useMoves } from './useMoves.ts'

export type NodeOf<K extends TreeNode['type']> = Extract<TreeNode, { type: K }>
export type PartProps<K extends TreeNode['type']> = { session: Session; node: NodeOf<K>; children?: ReactNode[] }

export const useTree = (session: Session) => useSyncExternalStore(session.subscribe, () => session.state().tree)

export const usePageFiles = (session: Session) => useSyncExternalStore(session.subscribe, session.pageFiles)

const nothing = (): Json => null

export const sends =
  (session: Session, node: TreeNode) =>
  <A extends unknown[]>(name: string, detail: (...args: A) => Json = nothing) =>
    node.events.includes(name) ? (...args: A) => void session.emit(node.id, name, detail(...args)) : undefined

type Moved<N, T> = { items: (node: N) => readonly T[]; order: (item: T) => unknown; apply: (held: readonly T[], detail: Json) => readonly T[] }

export function useMoved<N extends TreeNode, T>(session: Session, node: N, { items, order, apply }: Moved<N, T>) {
  const isSame = (held: TreeNode | undefined): held is N => held?.type === node.type
  const now = () => {
    const held = session.node(node.id)
    return JSON.stringify(isSame(held) ? items(held).map((item) => order(item)) : [])
  }
  const [sent, move] = useMoves(session, node.id, `${node.type}:${node.id}`, now)
  return [sent.reduce((held, detail) => apply(held, detail), items(node)), move] as const
}
