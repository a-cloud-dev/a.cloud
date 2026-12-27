import type { Signal } from '../theme/signal'

const ORDER: readonly Signal[] = ['blue', 'amber', 'teal', 'orange', 'violet', 'green', 'indigo', 'red']

const SHAPES = ['circle', 'square', 'diamond', 'triangle'] as const

export type Look = { signal: Signal; color: string; shape: (typeof SHAPES)[number]; dash: string | undefined }

export function lookOf(at: number, signal: Signal | undefined): Look {
  const worn = signal ?? ORDER[at % ORDER.length] ?? 'gray'
  return {
    signal: worn,
    color: `var(--signal-${worn})`,
    shape: SHAPES[at % SHAPES.length] ?? 'circle',
    dash: at < SHAPES.length ? undefined : '7 3',
  }
}

export function markerPath(shape: Look['shape'], x: number, y: number, size: number): string {
  switch (shape) {
    case 'circle':
      return `M${x - size},${y}a${size},${size} 0 1,0 ${2 * size},0a${size},${size} 0 1,0 ${-2 * size},0Z`
    case 'square': {
      const half = size * 0.9
      return `M${x - half},${y - half}h${2 * half}v${2 * half}h${-2 * half}Z`
    }
    case 'diamond': {
      const reach = size * 1.25
      return `M${x},${y - reach}L${x + reach},${y}L${x},${y + reach}L${x - reach},${y}Z`
    }
    case 'triangle': {
      const reach = size * 1.2
      return `M${x},${y - reach}L${x + reach},${y + reach * 0.75}L${x - reach},${y + reach * 0.75}Z`
    }
  }
}
