import { pathOf, type Joined } from './linkPaths'

export function Links({ links, width, height, loose, marked }: { links: readonly Joined[]; width: number; height: number; loose: string | null; marked: readonly (string | undefined)[] }) {
  return (
    <svg aria-hidden className="pointer-events-none absolute top-0 left-0" width={width} height={height} fill="none" strokeWidth={1.5} strokeLinejoin="round" strokeLinecap="round">
      {links.toSorted((a, b) => Number(marked.includes(a.key)) - Number(marked.includes(b.key))).map((link) => {
        const [x, y] = link.points.at(-1) ?? [0, 0]
        const on = marked.includes(link.key)
        return (
          <g key={link.key} data-link={link.key} data-late={link.late} data-marked={on || undefined} strokeWidth={on ? 2.5 : undefined} className={on ? 'stroke-primary' : link.late ? 'stroke-destructive' : 'stroke-subtle'}>
            <path d={pathOf(link.points)} />
            <path d={`M${x - 5},${y - 4}L${x},${y}L${x - 5},${y + 4}`} />
          </g>
        )
      })}
      {loose ? <path d={loose} className="stroke-primary" strokeDasharray="4 3" /> : null}
    </svg>
  )
}
