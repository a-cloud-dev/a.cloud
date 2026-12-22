import type { DocNode } from '../model/wire'
import { isBag, shape, type Bag } from './checks'
import { MAX_CHARACTERS, MAX_DEPTH, MAX_NODES } from './limits'
import { MARK_FIELDS, NODE_FIELDS } from './schema'
import { fitsGrid } from './tableGrid'

export type Problem = 'invalid' | 'tooLarge'

type Verdict = { ok: true; doc: DocNode } | { ok: false; problem: Problem }

type Budget = { nodes: number; characters: number }

const NODE_KEYS = new Set(['type', 'attrs', 'content', 'marks', 'text'])

class Rejected extends Error {
  constructor(readonly problem: Problem) {
    super(problem)
  }
}

function demand(condition: boolean, problem: Problem = 'invalid'): asserts condition {
  if (!condition) throw new Rejected(problem)
}

function charactersIn(value: unknown): number {
  if (typeof value === 'string') return value.length
  if (typeof value === 'number') return String(value).length
  if (Array.isArray(value)) return value.reduce((sum: number, item) => sum + charactersIn(item), 0)
  return isBag(value) ? Object.values(value).reduce((sum: number, item) => sum + charactersIn(item), 0) : 0
}

function spend(budget: Budget, characters: number): void {
  budget.characters -= characters
  demand(budget.characters >= 0, 'tooLarge')
}

function checkAttrs(attrs: unknown, fields: Parameters<typeof shape>[0] | undefined, budget: Budget): void {
  demand(fields !== undefined)
  if (attrs === undefined) return
  demand(isBag(attrs) && shape(fields)(attrs))
  for (const [name, value] of Object.entries(attrs)) if (name !== 'id') spend(budget, charactersIn(value))
}

function fieldsOf<T>(table: Readonly<Record<string, T>>, type: unknown): T | undefined {
  return typeof type === 'string' && Object.hasOwn(table, type) ? table[type] : undefined
}

function checkMarks(marks: unknown, budget: Budget): void {
  if (marks === undefined) return
  demand(Array.isArray(marks) && marks.length <= Object.keys(MARK_FIELDS).length)
  for (const mark of marks) {
    demand(isBag(mark) && Object.keys(mark).every((key) => key === 'type' || key === 'attrs'))
    checkAttrs(mark.attrs, fieldsOf(MARK_FIELDS, mark.type), budget)
  }
}

function checkText(node: Bag, budget: Budget): void {
  if (node.type !== 'text') return demand(node.text === undefined)
  demand(typeof node.text === 'string' && node.text.length > 0 && node.content === undefined)
  spend(budget, node.text.length)
}

function checkNode(node: unknown, depth: number, budget: Budget): void {
  demand(depth <= MAX_DEPTH, 'tooLarge')
  budget.nodes -= 1
  demand(budget.nodes >= 0, 'tooLarge')
  demand(isBag(node) && Object.keys(node).every((key) => NODE_KEYS.has(key)))
  checkAttrs(node.attrs, fieldsOf(NODE_FIELDS, node.type), budget)
  checkMarks(node.marks, budget)
  checkText(node, budget)
  if (node.content === undefined) return
  demand(Array.isArray(node.content))
  for (const child of node.content) checkNode(child, depth + 1, budget)
  if (node.type === 'table') demand(fitsGrid({ type: 'table', content: node.content }), 'tooLarge')
}

function checked(value: unknown): asserts value is DocNode {
  demand(isBag(value) && value.type === 'doc')
  checkNode(value, 0, { nodes: MAX_NODES, characters: MAX_CHARACTERS })
}

export function validateDocument(value: unknown): Verdict {
  try {
    checked(value)
    return { ok: true, doc: value }
  } catch (error) {
    if (error instanceof Rejected) return { ok: false, problem: error.problem }
    throw error
  }
}
