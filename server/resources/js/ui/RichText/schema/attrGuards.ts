import type { Align, Indent, ListAttrs, Spacing } from '../model/wire'

type Bag = Record<string, unknown>

const isBag = (value: unknown): value is Bag => typeof value === 'object' && value !== null && !Array.isArray(value)
const num = (value: unknown): number | undefined => (typeof value === 'number' && Number.isFinite(value) ? value : undefined)

export function asAlign(value: unknown): Align | null {
  return value === 'left' || value === 'center' || value === 'right' || value === 'justify' ? value : null
}

export function asIndent(value: unknown): Indent | null {
  if (!isBag(value)) return null
  return { left: num(value.left), right: num(value.right), firstLine: num(value.firstLine), hanging: num(value.hanging) }
}

export function asSpacing(value: unknown): Spacing | null {
  if (!isBag(value)) return null
  const rule = value.lineRule === 'auto' || value.lineRule === 'exact' || value.lineRule === 'atLeast' ? value.lineRule : undefined
  return { before: num(value.before), after: num(value.after), line: num(value.line), lineRule: rule }
}

export function asList(value: unknown): ListAttrs | null {
  if (!isBag(value)) return null
  const kind = value.kind === 'bullet' || value.kind === 'ordered' ? value.kind : null
  if (!kind) return null
  return {
    numId: typeof value.numId === 'number' ? value.numId : null,
    level: num(value.level) ?? 0,
    kind,
    format: typeof value.format === 'string' ? value.format : kind === 'bullet' ? 'bullet' : 'decimal',
    text: typeof value.text === 'string' ? value.text : kind === 'bullet' ? '•' : '%1.',
  }
}
