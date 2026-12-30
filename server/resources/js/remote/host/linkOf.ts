import { goOutside } from '@/ui/dom/outside'
import { isOutside } from '@a-cloud/ui/outside'
import { pageOf } from './path.ts'
import type { Session } from './session.ts'

const IN_APP = /^\/apps\/([a-z][a-z0-9-]{0,63})(?=[/?#]|$)/

export function followLink(session: Session, href: string) {
  if (isOutside(href)) goOutside(href)
  else session.follow(href)
}

export function linkOf(session: Session, to: string | undefined): string | null {
  if (to === undefined) return null
  return isOutside(to) ? to : (inOtherApp(session.plugin.id, to) ?? session.link(to))
}

export function inOtherApp(own: string, to: string): string | null {
  const [start = '', app] = IN_APP.exec(to) ?? []
  if (app === undefined || app === own) return null
  const rest = to.slice(start.length)
  return pageOf(app, rest.startsWith('/') ? rest : `/${rest}`)
}
