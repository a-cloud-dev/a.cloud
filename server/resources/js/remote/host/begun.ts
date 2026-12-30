import type { Errors } from '@a-cloud/ui/protocol'
import type { Tree } from '@a-cloud/ui/check'
import { tNow } from '@/i18n'
import { notifyError } from '@/ui/dom/snackbar'
import { withoutValues } from './begunAddress.ts'
import { arrival, take, type Carried, type Giver } from './carried.ts'
import { createHanding, type Sent } from './handing.ts'
import { warnOfReading } from './begunWarning.ts'
import { savingBy } from './saving.ts'
import { createTouch } from './touch.ts'

type Deps = { changed: () => void; windows: () => readonly number[] }
type Lead = 'held' | 'free' | 'ends'

const REFUSED: Errors = { visit: 'begun' }

export function createBegun(app: string, { changed, windows }: Deps) {
  const touch = createTouch(() => {
    nameWindows()
    changed()
  })
  const handing = createHanding(app)
  let current: Carried | null = null
  let isNew = false
  let isComing = false
  let isShown = false
  let before: ReadonlySet<number> = new Set()
  let named: ReadonlyMap<number, Carried> = new Map()
  let turn = 0

  const isStrict = (): boolean => !touch.isTouched() && current?.isLink !== true

  const nameWindows = () => {
    const from = current
    if (from) named = new Map([...named, ...windows().filter((id) => !before.has(id)).map((id): [number, Carried] => [id, from])])
  }

  const begin = (next: Carried | null) => {
    if (next === null) {
      if (touch.isTouched()) isShown = false
      return
    }
    if (!touch.isTouched()) nameWindows()
    before = new Set(windows())
    current = next
    isNew = true
    isShown = true
    handing.add(next)
    touch.begin()
  }

  const reading = async <T extends Sent>(message: T, send: (message: T, isHeld: boolean) => Promise<Errors>): Promise<Errors> => {
    const isHeld = isStrict()
    const errors = await send(message, isHeld)
    if (isHeld && Object.values(errors).some((one) => one.startsWith('failed '))) warnOfReading(app, message.path)
    return errors
  }

  const end = () => {
    touch.end()
    handing.end()
    current = null
    isShown = false
    named = new Map()
  }

  return {
    mounted: (again: () => void) => {
      turn += 1
      const mine = turn
      const coming = arrival()
      isComing = coming !== null
      if (!coming) return begin(take(app))
      void coming.then(() => {
        if (mine !== turn) return
        isComing = false
        const arrived = take(app)
        begin(arrived)
        if (!arrived) notifyError(tNow('begin.lost'))
        changed()
        again()
      })
    },
    isComing: () => isComing,
    once: () => {
      if (!current?.message || !isNew) return {}
      isNew = false
      return { begun: current.message }
    },
    drawn: touch.drawn,
    look: touch.look,
    free: touch.free,
    acted: (name: string, tree: Tree, node: number) => {
      if (handing.isEmpty() || !touch.did(name)) return
      const saving = savingBy(name, tree, node)
      if (saving) handing.pressed(saving)
    },
    sending: async <T extends Sent>(message: T, send: (message: T, isHeld: boolean) => Promise<Errors>): Promise<Errors> => {
      touch.look()
      if (message.method === 'get') return handing.followed(() => reading(message, send))
      if (!touch.isTouched()) return REFUSED
      touch.sent()
      if (handing.isEmpty()) return send(message, false)
      const errors = await handing.followed(() => handing.sending(message, (given) => send(given, false)))
      if (message.t === 'visit' && !message.background && Object.keys(errors).length === 0) {
        isShown = false
        named = new Map([...named].filter(([, of]) => of !== current))
        changed()
      }
      return errors
    },
    leadsOn: (isOwn: boolean): Lead => {
      if (!current || !touch.leadsOn(isOwn)) return 'held'
      if (current.message && before.size === 0) return 'ends'
      if (current.message) return 'free'
      isShown = false
      touch.release()
      return 'free'
    },
    addressFor: (url: URL): string => withoutValues(url, current?.message?.values ?? {}),
    left: (): boolean => {
      isShown = false
      if (touch.isTouched() || before.size > 0) return false
      end()
      return true
    },
    end,
    isStrict,
    holdsBack: () => !touch.isTouched(),
    isPassing: () => !handing.isEmpty(),
    shown: () => (isShown ? current : null),
    now: () => current,
    from: (window: number): Giver | undefined => (named.get(window) ?? (isShown && !touch.isTouched() && !before.has(window) ? current : null))?.from,
    file: handing.file,
    whatOf: handing.whatOf,
    rows: handing.rows,
  }
}
