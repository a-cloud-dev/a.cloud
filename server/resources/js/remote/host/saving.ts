import type { Tree, TreeNode } from '@a-cloud/ui/check'

export type Saving = 'submits' | 'may send' | null

const SUBMITS = 'mod+enter'
const TOOLBAR = '[role="toolbar"]'
const TOOLS: ReadonlySet<TreeNode['type']> = new Set(['Ribbon', 'FileBar', 'SelectionBar'])

const parentOf = (tree: Tree, id: number): TreeNode | undefined => [...tree.nodes.values()].find(({ children }) => children.includes(id))

const isWithin = (tree: Tree, id: number, matches: (node: TreeNode) => boolean): boolean => {
  const parent = parentOf(tree, id)
  return parent !== undefined && (matches(parent) || isWithin(tree, parent.id, matches))
}

const isTool = (tree: Tree, id: number): boolean => isWithin(tree, id, ({ type }) => TOOLS.has(type))

const isInForm = (tree: Tree, id: number): boolean => isWithin(tree, id, ({ type }) => type === 'Form')

const byForm = (tree: Tree, id: number): Saving => (isInForm(tree, id) ? 'submits' : 'may send')

const isSwitch = (node: TreeNode): boolean =>
  ('pressed' in node.props && node.props.pressed !== undefined) || ('expanded' in node.props && node.props.expanded !== undefined)

function byButton(tree: Tree, node: TreeNode): Saving {
  if (isTool(tree, node.id) || isSwitch(node)) return null
  return node.type === 'Button' && node.props.type === 'submit' ? byForm(tree, node.id) : 'may send'
}

function isBesideSend(tree: Tree, id: number): boolean {
  const row = parentOf(tree, id)
  if (row?.type !== 'Row' || isTool(tree, id)) return false
  return row.children.some((child) => {
    const beside = typeof child === 'number' ? tree.nodes.get(child) : undefined
    return beside?.type === 'Button' && (beside.props.variant === 'filled' || (beside.props.type === 'submit' && isInForm(tree, beside.id)))
  })
}

export function savingBy(name: string, tree: Tree, id: number, target: EventTarget | null): Saving {
  const node = tree.nodes.get(id)
  if (!node) return null
  if (name === 'submit') return node.type === 'Form' && !(target instanceof Element && target.closest(TOOLBAR)) ? 'submits' : null
  if (name === 'confirm') return node.type === 'Dialog' && !node.props.confirm?.danger ? 'submits' : null
  if (name === 'choose') return node.type === 'MomentPicker' && isBesideSend(tree, id) ? 'may send' : null
  if (name !== 'press') return null
  if (node.type === 'Hotkey') return node.props.keys === SUBMITS ? byForm(tree, id) : null
  return node.type === 'Button' || node.type === 'IconButton' ? byButton(tree, node) : null
}
