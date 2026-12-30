import type { Tree, TreeNode } from '@a-cloud/ui/check'

export type Saving = 'submits' | 'may send' | null

const SUBMITS = 'mod+enter'
const TOOLS: ReadonlySet<TreeNode['type']> = new Set(['Ribbon', 'FileBar', 'SelectionBar'])

const isTool = (tree: Tree, id: number): boolean => {
  const parent = [...tree.nodes.values()].find(({ children }) => children.includes(id))
  return parent !== undefined && (TOOLS.has(parent.type) || isTool(tree, parent.id))
}

export function savingBy(name: string, tree: Tree, id: number): Saving {
  const node = tree.nodes.get(id)
  if (name === 'submit' || (name === 'confirm' && node?.type === 'Dialog')) return 'submits'
  if (name === 'choose') return node?.type === 'MomentPicker' ? 'may send' : null
  if (name !== 'press' || !node) return null
  if (node.type === 'Hotkey') return node.props.keys === SUBMITS ? 'submits' : null
  if (node.type === 'Button' && node.props.type === 'submit') return 'submits'
  if ((node.type !== 'Button' && node.type !== 'IconButton') || isTool(tree, id)) return null
  return ('pressed' in node.props && node.props.pressed !== undefined) || ('expanded' in node.props && node.props.expanded !== undefined) ? null : 'may send'
}
