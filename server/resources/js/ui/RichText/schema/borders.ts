import { drawnColor, drawnNumber } from './drawn'

type Side = { style?: unknown; width?: unknown; color?: unknown }
type Bag = Record<string, Side | undefined>

const EDGES = ['top', 'right', 'bottom', 'left'] as const
const LINE_STYLES: Readonly<Record<string, string>> = { single: 'solid', double: 'double', dotted: 'dotted', dashed: 'dashed', thick: 'solid' }

const isBag = (value: unknown): value is Bag => typeof value === 'object' && value !== null && !Array.isArray(value)

function sideCss(edge: string, side: Side | undefined): string | null {
  if (!side || typeof side.style !== 'string') return null
  if (side.style === 'none' || side.style === 'nil') return `border-${edge}:0 none`
  const width = Math.max(0.5, drawnNumber(side.width) ?? 0.5)
  const line = Object.hasOwn(LINE_STYLES, side.style) ? LINE_STYLES[side.style] : 'solid'
  return `border-${edge}:${width}pt ${line} ${drawnColor(side.color) ?? '#000000'}`
}

export function bordersCss(value: unknown): string[] {
  if (!isBag(value)) return []
  return EDGES.map((edge) => sideCss(edge, value[edge])).filter((rule): rule is string => rule !== null)
}
