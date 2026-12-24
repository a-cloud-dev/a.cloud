import { leaveTo } from '@/ui/hooks/leave'
import { openInTab } from '@/ui/hooks/openTab'
import { isOutside } from '@/ui/OutsideLink'
import type { Session } from './session.ts'

export const targetOf = (href: string): string | undefined => (href.toLowerCase().startsWith('https:') ? '_blank' : undefined)

export function followLink(session: Session, href: string) {
  if (!isOutside(href)) session.follow(href)
  else if (targetOf(href)) openInTab(href)
  else leaveTo(href)
}

export function linkOf(session: Session, to: string | undefined): string | null {
  if (to === undefined) return null
  return isOutside(to) ? to : session.link(to)
}
