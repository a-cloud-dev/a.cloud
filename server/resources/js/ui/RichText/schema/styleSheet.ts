import { fontStack } from './fonts'
import { lineHeightOf, styleClass } from './paragraphStyle'
import { pt } from './units'
import type { StyleResolver } from './styles'

function rule(selector: string, resolver: StyleResolver, styleId: string | null): string {
  const resolved = resolver.resolve(styleId, null)
  const run = resolved.run
  const parts = [`font-family:${fontStack(run.fontFamily ?? resolver.defaults.fontFamily)}`, `font-size:${pt(run.fontSize ?? resolver.defaults.fontSize)}`]
  parts.push(run.bold ? 'font-weight:700' : 'font-weight:400')
  parts.push(run.italic ? 'font-style:italic' : 'font-style:normal')
  if (run.color) parts.push(`color:${run.color}`)
  if (resolved.align) parts.push(`text-align:${resolved.align}`)
  const line = lineHeightOf(resolved.spacing)
  if (line) parts.push(`line-height:${line}`)
  parts.push(`margin-top:${pt(resolved.spacing?.before ?? 0)}`)
  parts.push(`margin-bottom:${pt(resolved.spacing?.after ?? 0)}`)
  if (resolved.indent?.left !== undefined) parts.push(`padding-left:${pt(resolved.indent.left)}`)
  if (resolved.indent?.right !== undefined) parts.push(`padding-right:${pt(resolved.indent.right)}`)
  const first = resolved.indent?.hanging ? -resolved.indent.hanging : resolved.indent?.firstLine
  if (first !== undefined) parts.push(`text-indent:${pt(first)}`)
  return `${selector}{${parts.join(';')}}`
}

function pageRule(width: number, height: number): string {
  return `@page{size:${width}pt ${height}pt;margin:0}`
}

export function styleSheetText(resolver: StyleResolver): string {
  const rules = [rule('.ps-Normal', resolver, null)]
  for (const id of resolver.styleIds()) if (id !== 'Normal') rules.push(rule(`.${styleClass(id, null)}`, resolver, id))
  return rules.join('\n')
}

export function pageSheetText(resolver: StyleResolver, page: { width: number; height: number }): string {
  return `${styleSheetText(resolver)}\n${pageRule(page.width, page.height)}`
}
