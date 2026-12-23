import type { Joined } from './linkPaths'

export function Links({ links, width, height, loose }: { links: readonly Joined[]; width: number; height: number; loose: string | null }) {
  return (
    <svg aria-hidden className="pointer-events-none absolute top-0 left-0" width={width} height={height} fill="none" strokeWidth={1.5} strokeLinejoin="round" strokeLinecap="round">
      {links.map((link) => (
        <g key={link.key} data-link={link.key} data-late={link.late} className={link.late ? 'stroke-destructive' : 'stroke-subtle'}>
          <path d={link.path} />
          <path d={link.head} />
        </g>
      ))}
      {loose ? <path d={loose} className="stroke-primary" strokeDasharray="4 3" /> : null}
    </svg>
  )
}
