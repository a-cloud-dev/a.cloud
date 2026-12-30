import type { MouseEvent, ReactNode } from 'react'
import { insideApps } from './dom/address'
import { followLink } from './dom/followLink'

const LOOK = 'text-primary underline underline-offset-2'

export function TextLink({ href, from, children }: { href?: string; from: string; children: ReactNode }) {
  const inside = href === undefined ? null : insideApps(href)
  if (inside === null)
    return (
      <a href={href} target="_blank" rel="noopener noreferrer" className={LOOK}>
        {children}
      </a>
    )
  const follow = (event: MouseEvent) => {
    event.preventDefault()
    followLink(inside, from)
  }
  return (
    <a href={inside} onClick={follow} onAuxClick={(event) => (event.button === 1 ? follow(event) : undefined)} className={LOOK}>
      {children}
    </a>
  )
}
