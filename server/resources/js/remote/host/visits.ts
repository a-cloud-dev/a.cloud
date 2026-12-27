import type { Errors, GuestMessage } from '@a-cloud/ui/protocol'
import { VISIT_WINDOW_MS, VISITS_PER_WINDOW, VISITS_UNASKED } from '../limits.ts'

export type Visit = Extract<GuestMessage, { t: 'visit' }>

type Deps = {
  start: (visit: Visit) => Promise<Errors>
  answer: (visit: Visit, errors: Errors) => void
  visiting: (is: boolean) => void
  fail: (reason: string) => void
  now: () => number
  later: (run: () => void, ms: number) => () => void
}

const passed = ({ download }: Visit): Errors => (download === undefined ? {} : { download: 'passed' })

export function createVisits({ start, answer, visiting, fail, now, later }: Deps) {
  let changes: Visit[] = []
  let beside: Visit[] = []
  let read: Visit | null = null
  let current: { visit: Visit } | null = null
  let started: number[] = []
  let unasked = 0
  let cancel: (() => void) | null = null

  const wait = (): number => {
    started = started.filter((at) => now() - at < VISIT_WINDOW_MS)
    return started.length < VISITS_PER_WINDOW ? 0 : (started[0] ?? 0) + VISIT_WINDOW_MS - now()
  }

  const run = (visit: Visit) => {
    started = [...started, now()]
    return start(visit)
  }

  const lead = (visit: Visit) => {
    if (current) answer(current.visit, passed(current.visit))
    const running = { visit }
    current = running
    visiting(true)
    void run(visit).then((errors) => {
      if (current !== running) return
      current = null
      answer(visit, errors)
      pump()
      if (current === null) visiting(false)
    })
  }

  const next = (): (() => void) | null => {
    const [background] = beside
    if (background)
      return () => {
        beside = beside.slice(1)
        void run(background).then((errors) => answer(background, errors))
      }
    const latest = read
    const isFree = current === null && changes.length === 0
    if (latest && (current?.visit.method === 'get' || isFree))
      return () => {
        read = null
        lead(latest)
      }
    const [change] = changes
    if (current !== null || !change) return null
    return () => {
      changes = changes.slice(1)
      lead(change)
    }
  }

  const pump = () => {
    if (cancel) return
    for (let go = next(); go; go = next()) {
      const delay = wait()
      if (delay > 0) {
        cancel = later(() => {
          cancel = null
          pump()
        }, delay)
        return
      }
      go()
    }
  }

  return {
    add: (visit: Visit) => {
      const isChange = !visit.background && visit.method !== 'get'
      if (wait() > 0 || (isChange && current !== null)) unasked += 1
      if (unasked === VISITS_UNASKED + 1) fail('too many visits')
      if (unasked > VISITS_UNASKED) return
      if (visit.background) beside = [...beside, visit]
      else if (visit.method === 'get') {
        if (read) answer(read, passed(read))
        read = visit
      } else changes = [...changes, visit]
      pump()
    },
    isWaiting: () => current !== null || read !== null || changes.length > 0 || beside.length > 0,
    acted: () => {
      unasked = 0
    },
    drop: () => {
      cancel?.()
      cancel = null
      changes = []
      beside = []
      read = null
      current = null
    },
  }
}
