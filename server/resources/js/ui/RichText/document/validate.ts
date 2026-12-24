import type { DocNode } from '../model/wire'
import { isBag, shape, type Bag } from './checks'
import { MAX_DEPTH } from './limits'
import { MARK_FIELDS, NODE_FIELDS } from './schema'
import { fitsGrid } from './tableGrid'

export type Problem = 'invalid' | 'tooLarge'

type Verdict = { ok: true; doc: DocNode } | { ok: false; problem: Problem }

const NODE_KEYS = new Set(['type', 'attrs', 'content', 'marks', 'text'])

class Rejected extends Error {
  constructor(readonly problem: Problem) {
    super(problem)
  }
}

function demand(condition: boolean, problem: Problem = 'invalid'): asserts condition {
  if (!condition) throw new Rejected(problem)
}

function checkAttrs(attrs: unknown, fields: Parameters<typeof shape>[0] | undefined): void {
  demand(fields !== undefined)
  if (attrs === undefined) return
  demand(isBag(attrs) && shape(fields)(attrs))
}

function fieldsOf<T>(table: Readonly<Record<string, T>>, type: unknown): T | undefined {
  return typeof type === 'string' && Object.hasOwn(table, type) ? table[type] : undefined
}

function checkMarks(marks: unknown): void {
  if (marks === undefined) return
  demand(Array.isArray(marks) && marks.length <= Object.keys(MARK_FIELDS).length)
  for (const mark of marks) {
    demand(isBag(mark) && Object.keys(mark).every((key) => key === 'type' || key === 'attrs'))
    checkAttrs(mark.attrs, fieldsOf(MARK_FIELDS, mark.type))
  }
}

function checkText(node: Bag): void {
  if (node.type !== 'text') return demand(node.text === undefined)
  demand(typeof node.text === 'string' && node.text.length > 0 && node.content === undefined)
}

function checkNode(node: unknown, depth: number): void {
  demand(depth <= MAX_DEPTH, 'tooLarge')
  demand(isBag(node) && Object.keys(node).every((key) => NODE_KEYS.has(key)))
  checkAttrs(node.attrs, fieldsOf(NODE_FIELDS, node.type))
  checkMarks(node.marks)
  checkText(node)
  if (node.content === undefined) return
  demand(Array.isArray(node.content))
  for (const child of node.content) checkNode(child, depth + 1)
  if (node.type === 'table') demand(fitsGrid({ type: 'table', content: node.content }), 'tooLarge')
}

function checked(value: unknown): asserts value is DocNode {
  demand(isBag(value) && value.type === 'doc')
  checkNode(value, 0)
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
