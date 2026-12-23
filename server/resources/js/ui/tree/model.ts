import type { LucideIcon } from '../Icon'

export type TreeNode = {
  key: string
  parentKey: string | null
  title: string
  hasChildren: boolean
  emoji?: string
  icon?: LucideIcon
  muted?: boolean
  href?: string
}

export type TreeMove = { key: string; parentKey: string | null; beforeKey: string | null }

export type TreeZone = 'before' | 'inside' | 'after'

export type TreeStep = 'up' | 'down' | 'in' | 'out'

export type TreeRow = { node: TreeNode; depth: number; open: boolean; position: number; count: number; isWaiting: boolean }

type Groups = ReadonlyMap<string | null, readonly TreeNode[]>

function groupsOf(nodes: readonly TreeNode[]): Groups {
  const groups = new Map<string | null, TreeNode[]>()
  for (const node of nodes) {
    const group = groups.get(node.parentKey)
    if (group) group.push(node)
    else groups.set(node.parentKey, [node])
  }
  return groups
}

export function rowsOf(nodes: readonly TreeNode[], openKeys: readonly string[]): TreeRow[] {
  const groups = groupsOf(nodes)
  const opened = new Set(openKeys)
  const rows: TreeRow[] = []
  const visit = (parentKey: string | null, depth: number) => {
    const siblings = groups.get(parentKey) ?? []
    siblings.forEach((node, index) => {
      const open = node.hasChildren && opened.has(node.key)
      rows.push({ node, depth, open, position: index + 1, count: siblings.length, isWaiting: open && !groups.has(node.key) })
      if (open) visit(node.key, depth + 1)
    })
  }
  visit(null, 0)
  return rows
}

function isWithin(nodes: readonly TreeNode[], key: string | null, ancestor: string): boolean {
  const parents = new Map(nodes.map((node) => [node.key, node.parentKey]))
  const seen = new Set<string>()
  let at = key
  while (at !== null && !seen.has(at)) {
    if (at === ancestor) return true
    seen.add(at)
    at = parents.get(at) ?? null
  }
  return false
}

function siblingsOf(nodes: readonly TreeNode[], parentKey: string | null): readonly TreeNode[] {
  return groupsOf(nodes).get(parentKey) ?? []
}

function followerOf(nodes: readonly TreeNode[], node: TreeNode): string | null {
  const siblings = siblingsOf(nodes, node.parentKey)
  return siblings[siblings.findIndex((sibling) => sibling.key === node.key) + 1]?.key ?? null
}

function changed(nodes: readonly TreeNode[], move: TreeMove): TreeMove | null {
  const node = nodes.find((entry) => entry.key === move.key)
  if (!node || isWithin(nodes, move.parentKey, move.key)) return null
  return node.parentKey === move.parentKey && followerOf(nodes, node) === move.beforeKey ? null : move
}

export function dropMove(nodes: readonly TreeNode[], key: string, target: TreeNode, zone: TreeZone): TreeMove | null {
  if (key === target.key) return null
  if (zone === 'inside') return changed(nodes, { key, parentKey: target.key, beforeKey: null })
  if (zone === 'before') return changed(nodes, { key, parentKey: target.parentKey, beforeKey: target.key })
  const rest = siblingsOf(nodes, target.parentKey).filter((sibling) => sibling.key !== key)
  const next = rest[rest.findIndex((sibling) => sibling.key === target.key) + 1]
  return changed(nodes, { key, parentKey: target.parentKey, beforeKey: next?.key ?? null })
}

export function stepMove(nodes: readonly TreeNode[], node: TreeNode, step: TreeStep): TreeMove | null {
  const siblings = siblingsOf(nodes, node.parentKey)
  const index = siblings.findIndex((sibling) => sibling.key === node.key)
  const previous = siblings[index - 1]
  if (step === 'up') return previous ? { key: node.key, parentKey: node.parentKey, beforeKey: previous.key } : null
  if (step === 'down') return siblings[index + 1] ? { key: node.key, parentKey: node.parentKey, beforeKey: siblings[index + 2]?.key ?? null } : null
  if (step === 'in') return previous ? { key: node.key, parentKey: previous.key, beforeKey: null } : null
  const parent = nodes.find((entry) => entry.key === node.parentKey)
  return parent ? { key: node.key, parentKey: parent.parentKey, beforeKey: followerOf(nodes, parent) } : null
}

export function zoneAt(offset: number, height: number): TreeZone {
  const ratio = offset / Math.max(1, height)
  return ratio < 0.25 ? 'before' : ratio > 0.75 ? 'after' : 'inside'
}
