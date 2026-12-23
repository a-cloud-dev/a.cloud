import { drawnNumber } from './drawn'

const GAP = 9

type Margins = { top: number; right: number; bottom: number; left: number }

function margins(value: unknown): Margins | null {
  if (typeof value !== 'object' || value === null) return null
  const read = (key: keyof Margins) => {
    const found = Object.entries(value).find(([name]) => name === key)?.[1]
    return drawnNumber(found) ?? 0
  }
  return { top: read('top'), right: read('right'), bottom: read('bottom'), left: read('left') }
}

export function imageWrapCss(wrap: unknown, margin: unknown): string {
  const own = margins(margin)
  const space = (side: 'left' | 'right') => {
    const fallback = { top: 0, right: side === 'left' ? GAP : 0, bottom: GAP / 2, left: side === 'right' ? GAP : 0 }
    const m = own ?? fallback
    return `margin:${m.top}pt ${m.right}pt ${m.bottom}pt ${m.left}pt`
  }
  if (wrap === 'left') return `float:left;${space('left')}`
  if (wrap === 'right') return `float:right;${space('right')}`
  if (wrap === 'break') return 'display:block;clear:both'
  return ''
}
