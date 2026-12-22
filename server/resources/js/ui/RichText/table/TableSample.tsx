import { backgroundFor, type TableTemplate } from './templates'

const ROWS = 4
const COLS = 4
const WIDTH = 56
const HEIGHT = WIDTH * 0.7

export function TableSample({ template }: { template: TableTemplate }) {
  const cell = WIDTH / COLS
  const row = HEIGHT / ROWS
  return (
    <svg width={WIDTH} height={HEIGHT} viewBox={`0 0 ${WIDTH} ${HEIGHT}`} aria-hidden>
      {Array.from({ length: ROWS }, (_, r) =>
        Array.from({ length: COLS }, (_, c) => (
          <rect key={`${r}-${c}`} x={c * cell + 0.5} y={r * row + 0.5} width={cell - 1} height={row - 1} fill={backgroundFor(template, r) ?? undefined} strokeWidth="1" className={backgroundFor(template, r) ? 'stroke-input' : 'fill-white stroke-input'} />
        )),
      )}
    </svg>
  )
}
