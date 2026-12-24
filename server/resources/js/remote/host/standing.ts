import { keptTree, type Tree, type TreeNode } from '@a-cloud/ui/check'

const SECTIONS: ReadonlySet<TreeNode['type'] | undefined> = new Set(['NavSection'])
const NAVIGATION: ReadonlySet<TreeNode['type'] | undefined> = new Set(['NavSection', 'NavAction'])

const pageOf = (tree: Tree) => tree.roots.map((id) => tree.nodes.get(id)).find((node) => node?.type === 'Page')

const childrenOf = (tree: Tree, types: ReadonlySet<TreeNode['type'] | undefined>): number[] =>
  (pageOf(tree)?.children ?? []).filter((child) => typeof child === 'number').filter((child) => types.has(tree.nodes.get(child)?.type))

export const navSections = (tree: Tree): number[] => childrenOf(tree, SECTIONS)

export function standingTree(tree: Tree): Tree {
  const kept = keptTree(tree)
  const page = pageOf(tree)
  if (!page) return kept
  const navigation = childrenOf(tree, NAVIGATION)
  if (navigation.length === 0) return kept
  const nodes = new Map(kept.nodes).set(page.id, { ...page, children: navigation })
  const pending: (number | string)[] = [...navigation]
  for (let id = pending.pop(); id !== undefined; id = pending.pop()) {
    const node = typeof id === 'number' ? tree.nodes.get(id) : undefined
    if (!node) continue
    nodes.set(node.id, node)
    pending.push(...node.children)
  }
  return { nodes, roots: [page.id, ...kept.roots] }
}
