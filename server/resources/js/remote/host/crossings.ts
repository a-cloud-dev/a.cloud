import { router } from '@inertiajs/react'
import { fromOf } from '@/ui/dom/crossing'
import { appOf, isStart } from './arrivals.ts'
import { carry, isAwaited, type Giver } from './carried.ts'
import { READING } from './reading.ts'
import { windowIds } from './kept.ts'
import { leaveOthers, sessions } from './openSessions.ts'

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
  if (from === null || here === to || isStart(to, url)) return null
  const app = from === '' ? here : from
  if (app === null || app === to || (app !== here && !hasWindow(app))) return null
  return giverOf(app, `${location.pathname}${location.search}`)
}

export function watchCrossings(): () => void {
  const stops = [
    router.on('before', ({ detail: { visit } }) => {
      const to = appOf(visit.url.pathname)
      if (visit.method !== 'get' || to === null) return
      const address = `${visit.url.pathname}${visit.url.search}`
      const from = isAwaited(address) ? null : linkedFrom(to, visit.url)
      if (from || sessions.get(to)?.begun.holdsBack()) Object.assign(visit.headers, READING)
      if (from && !visit.prefetch) carry({ app: to, message: null, nodes: {}, from, isTab: false }, address)
    }),
    router.on('navigate', ({ detail: { page } }) => leaveOthers(new URL(page.url, location.origin).pathname)),
  ]
  return () => stops.forEach((stop) => stop())
}
