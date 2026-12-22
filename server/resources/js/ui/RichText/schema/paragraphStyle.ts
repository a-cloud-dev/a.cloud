import { pt } from './units'
import type { Align, Indent, ListAttrs, Spacing } from '../model/wire'

export type ParagraphAttrsValue = {
  id: string | null
  styleId: string | null
  align: Align | null
  indent: Indent | null
  spacing: Spacing | null
  list: ListAttrs | null
}

export const LIST_STEP_PT = 36
const LIST_HANGING_PT = 18

export function lineHeightOf(spacing: Spacing | null | undefined): string | null {
  if (!spacing || spacing.line === undefined) return null
  if (spacing.lineRule === 'exact' || spacing.lineRule === 'atLeast') return pt(spacing.line)
  return String(spacing.line)
}

export function styleClass(styleId: string | null, level: number | null): string {
  const id = styleId ?? (level ? `Heading${level}` : 'Normal')
  return `ps-${id.replaceAll(/[^a-zA-Z0-9_-]/g, '_')}`
}

export function paragraphCss(attrs: ParagraphAttrsValue): string {
  const parts: string[] = []
  if (attrs.align) parts.push(`text-align:${attrs.align}`)
  const spacing = attrs.spacing
  const line = lineHeightOf(spacing)
  if (line) parts.push(`line-height:${line}`)
  if (spacing?.before !== undefined) parts.push(`margin-top:${pt(spacing.before)}`)
  if (spacing?.after !== undefined) parts.push(`margin-bottom:${pt(spacing.after)}`)
  const indent = attrs.indent
  if (attrs.list) {
    parts.push(`padding-left:${pt(indent?.left ?? (attrs.list.level + 1) * LIST_STEP_PT)}`)
    parts.push(`text-indent:${pt(-(indent?.hanging ?? LIST_HANGING_PT))}`)
  } else if (indent) {
    if (indent.left !== undefined) parts.push(`padding-left:${pt(indent.left)}`)
    const first = indent.hanging ? -indent.hanging : indent.firstLine
    if (first !== undefined) parts.push(`text-indent:${pt(first)}`)
  }
  if (indent?.right !== undefined) parts.push(`padding-right:${pt(indent.right)}`)
  return parts.join(';')
}
