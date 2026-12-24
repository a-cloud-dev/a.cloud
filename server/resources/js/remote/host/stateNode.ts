import type { TreeNode } from '@a-cloud/ui/check'
import type { Session } from './session.ts'

type States = { [T in 'RibbonState' | 'FileBarState']: Extract<TreeNode, { type: T }> }

const isOf = <T extends keyof States>(node: TreeNode | undefined, type: T): node is States[T] => node?.type === type

export function stateNode<T extends keyof States>(session: Session, id: number, type: T): States[T] | undefined {
  for (const child of session.node(id)?.children ?? []) {
    const node = typeof child === 'string' ? undefined : session.node(child)
    if (isOf(node, type)) return node
  }
  return undefined
}
