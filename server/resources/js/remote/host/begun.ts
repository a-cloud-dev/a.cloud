import type { BegunMessage } from '@a-cloud/ui/begin'
import type { Errors } from '@a-cloud/ui/protocol'
import type { Tree } from '@a-cloud/ui/check'
import { tNow } from '@/i18n'
import { notifyError } from '@/ui/dom/snackbar'
import { withoutValues } from './begunAddress.ts'
import { arrival, take, type Carried, type Giver } from './carried.ts'
import { createHanding, type Sent } from './handing.ts'
import { warnOfReading } from './begunWarning.ts'
import { savingBy } from './saving.ts'
import { createTouch, type Handled } from './touch.ts'

type Deps = { changed: () => void; windows: () => readonly number[]; close: (window: number) => void }
type Lead = 'held' | 'free' | 'ends'
type Acted = { name: string; seq: number; node: number; tree: Tree }

const REFUSED: Errors = { visit: 'begun' }

const questionsIn = (tree: Tree): ReadonlySet<number> => new Set([...tree.nodes.values()].flatMap((node) => (node.type === 'Dialog' && node.props.open ? [node.id] : [])))

export function createBegun(app: string, { changed, windows, close }: Deps) {
  const touch = createTouch(() => {
    nameWindows()
    changed()
  })
  const handing = createHanding(app)
  let current: Carried | null = null
  let isComing = false
  let isShown = false
  let hasWindow = false
  let before: ReadonlySet<number> = new Set()
  let named: ReadonlyMap<number, Carried> = new Map()
  let turn = 0

  const isStrict = (): boolean => !touch.isTouched() && current?.isLink !== true

  const ownWindows = (): number[] => windows().filter((id) => !before.has(id))

  const nameWindows = () => {
    const from = current
    if (from) named = new Map([...named, ...ownWindows().map((id): [number, Carried] => [id, from])])
  }

  const begin = (next: Carried | null) => {
    if (next === null) {
      if (touch.isTouched()) isShown = false
      return
    }
    if (!touch.isTouched()) nameWindows()
    before = new Set(windows())
    current = next
    isShown = true
    hasWindow = false
    handing.add(next)
    touch.begin()
  }

  const reading = async <T extends Sent>(message: T, send: (message: T, isHeld: boolean) => Promise<Errors>): Promise<Errors> => {
    const isHeld = isStrict()
    const errors = await send(message, isHeld)
    if (isHeld && Object.values(errors).some((one) => one.startsWith('failed '))) warnOfReading(app, message.path)
    return errors
  }

  const forget = () => {
    handing.end()
    current = null
    isShown = false
    named = new Map()
  }

  const end = () => {
    touch.end()
    forget()
  }

  return {
    mounted: (again: () => void) => {
      touch.arrived()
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
    given: (): { begun?: BegunMessage } => {
      if (!isShown || !current?.message || ownWindows().length > 0) return {}
      if (touch.isTouched() || hasWindow) {
        isShown = false
        return {}
      }
      touch.begin()
      return { begun: current.message }
    },
    drawn: (tree: Tree, state: Omit<Handled, 'questions'>) => {
      hasWindow ||= current !== null && ownWindows().length > 0
      touch.drawn()
      touch.handled({ ...state, questions: questionsIn(tree) })
    },
    look: touch.look,
    free: touch.free,
    mayWrite: touch.mayWrite,
    acted: ({ name, seq, node, tree }: Acted) => {
      const input = handing.isEmpty() ? null : touch.did({ name, seq, questions: questionsIn(tree) })
      if (input) handing.pressed(savingBy(name, tree, node, input.target), input)
    },
    leading: () => touch.goes('leads'),
    sending: async <T extends Sent>(message: T, send: (message: T, isHeld: boolean) => Promise<Errors>): Promise<Errors> => {
      if (message.method === 'get') {
        if (message.t === 'call') touch.goes('asks')
        return reading(message, send)
      }
      if (!touch.mayWrite()) return REFUSED
      if (handing.isEmpty()) return send(message, false)
      const errors = await handing.sending(message, (given) => send(given, false))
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
      if (current.message) {
        touch.settle()
        return 'free'
      }
      isShown = false
      touch.release()
      return 'free'
    },
    addressFor: (url: URL): string => withoutValues(url, touch.isTouched() ? {} : (current?.message?.values ?? {})),
    left: (): boolean => {
      isShown = false
      if (touch.isTouched()) return false
      if (before.size === 0) {
        end()
        return true
      }
      const own = ownWindows()
      touch.drop()
      forget()
      own.forEach(close)
      return false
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
