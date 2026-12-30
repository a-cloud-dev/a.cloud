import { router } from '@inertiajs/react'
import { appOf } from '@/ui/dom/address'
import { fromOf } from '@/ui/dom/crossing'
import { isOwnVisit } from '@/ui/dom/ownVisits'
import { carry, isAwaited, type Giver } from './carried.ts'
import { READING } from './reading.ts'
import { windowIds } from './kept.ts'
import { leaveOthers, openSessions, sessions } from './openSessions.ts'
import type { Session } from './session.ts'

function giverOf(app: string, address: string): Giver | null {
  const session = sessions.get(app)
  if (!session) return null
  const { name, logo, icon } = session.plugin
  return { app, name, logo, icon, address }
}

const hasWindow = (app: string): boolean => {
  const session = sessions.get(app)
  return session !== undefined && windowIds(session.state().tree).length > 0
}

function linkedFrom(to: string, url: URL): Giver | null {
  const here = appOf(location.pathname)
  const from = fromOf(`${url.pathname}${url.search}`) ?? null
  if (from === null || here === to || url.search === '') return null
  const app = from === '' ? here : from
  if (app === null || app === to || (app !== here && !hasWindow(app))) return null
  return giverOf(app, `${location.pathname}${location.search}`)
}

const placeOf = (pathname: string): string => pathname.replace(/\/$/, '')

function openAnew(session: Session, address: string): void {
  let hasLanded = false
  router.visit(address, {
    onSuccess: () => {
      hasLanded = true
    },
    onFinish: () => {
      if (!hasLanded) session.retry()
    },
  })
}

export function watchCrossings(): () => void {
  const stops = [
    router.on('before', ({ detail: { visit } }) => {
      const { url, prefetch, async: isBeside } = visit
      const to = appOf(url.pathname)
      if (visit.method !== 'get') return
      if (!prefetch && !isBeside) openSessions().filter(({ plugin }) => plugin.id !== to).forEach(({ begun }) => begun.leading())
      if (to === null) return
      const session = sessions.get(to)
      const isLeading = !prefetch && !isBeside && appOf(location.pathname) === to && placeOf(url.pathname) !== placeOf(location.pathname)
      const lead = isLeading ? (session?.begun.leadsOn(isOwnVisit()) ?? 'held') : 'held'
      if (session && lead === 'ends') {
        const address = session.begun.addressFor(url)
        session.endBegun()
        openAnew(session, address)
        return false
      }
      if (session && !isAwaited(`${url.pathname}${url.search}`)) url.href = new URL(session.begun.addressFor(url), url).href
      const address = `${url.pathname}${url.search}`
      const from = isAwaited(address) ? null : linkedFrom(to, url)
      if (lead === 'held' && session?.begun.isStrict()) Object.assign(visit.headers, READING)
      if (from && !prefetch) carry({ app: to, message: null, nodes: {}, from, isTab: false, isLink: true }, address)
    }),
    router.on('navigate', ({ detail: { page } }) => leaveOthers(new URL(page.url, location.origin).pathname)),
  ]
  return () => stops.forEach((stop) => stop())
}
