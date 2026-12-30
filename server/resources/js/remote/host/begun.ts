import type { Errors, GuestMessage, Json } from '@a-cloud/ui/protocol'
import type { Tree } from '@a-cloud/ui/check'
import { arrival, take, type Carried } from './carried.ts'
import { httpApi } from '@/http/client'
import { tNow } from '@/i18n'
import { isPressedInFrame, realInputs } from '@/ui/dom/realInput'
import { notifyError } from '@/ui/dom/snackbar'

type Sent = Extract<GuestMessage, { t: 'visit' | 'call' }>
type Data = Record<string, Json>

const PRESS_LASTS_MS = 5000
const REFUSED: Errors = { visit: 'begun' }

const swapped = (value: Json, given: ReadonlyMap<string, string>): Json => {
  if (typeof value === 'string') return given.get(value) ?? value
  if (Array.isArray(value)) return value.map((one) => swapped(one, given))
  return typeof value === 'object' && value !== null ? swappedIn(value, given) : value
}

const swappedIn = (data: Data, given: ReadonlyMap<string, string>): Data => Object.fromEntries(Object.entries(data).map(([name, value]) => [name, swapped(value, given)]))

const shownFiles = (tree: Tree): Set<string> => new Set([...tree.nodes.values()].flatMap((node) => (node.type === 'BegunFiles' ? node.props.files.map(({ id }) => id) : [])))

export function createBegun(app: string, changed: () => void) {
  let carried: Carried | null = null
  let isNew = false
  let isComing = false
  let isTouched = true
  let isSaved = false
  let [turn, since, before] = [0, 0, 0]
  let given = new Map<string, string>()

  const begin = (next: Carried | null) => {
    carried = next
    isNew = next !== null
    isTouched = next === null
    isSaved = false
    given = new Map()
    since = performance.now()
    before = realInputs()
  }

  const isPressed = () => realInputs() > before || (performance.now() - since > PRESS_LASTS_MS && isPressedInFrame())

  const handOver = async (id: string, { message, nodes, from }: Carried): Promise<void> => {
    const node = nodes[id]
    if (given.has(id) || node === undefined) return
    const answer = await httpApi.handOver(app, { what: message.what, node, from: from.app })
    given.set(id, answer.id)
  }

  const withFiles = async <T extends Sent>(message: T, tree: Tree, now: Carried, send: (message: T) => Promise<Errors>): Promise<Errors> => {
    const written = JSON.stringify([message.data ?? null, message.files ?? []])
    const wanted = Object.keys(now.nodes).filter((id) => written.includes(`"${id}"`))
    if (wanted.length === 0) return send(message)
    const shown = shownFiles(tree)
    try {
      if (!wanted.every((id) => shown.has(id))) throw new Error('only files shown in BegunFiles are handed over')
      await Promise.all(wanted.map((id) => handOver(id, now)))
    } catch (cause) {
      console.warn(`plugin ${app}: ${String(cause)}`)
      return { files: tNow('begin.refused') }
    }
    return send({ ...message, data: message.data && swappedIn(message.data, given), files: message.files?.map((id) => given.get(id) ?? id) })
  }

  return {
    mounted: (again: () => void) => {
      turn += 1
      const mine = turn
      const coming = arrival()
      isComing = coming !== null
      begin(coming ? null : take(app))
      void coming?.then(() => {
        if (mine !== turn) return
        isComing = false
        begin(take(app))
        if (!carried) notifyError(tNow('begin.lost'))
        changed()
        again()
      })
    },
    isComing: () => isComing,
    once: () => {
      if (!carried || !isNew) return {}
      isNew = false
      return { begun: carried.message }
    },
    acted: () => {
      isTouched ||= isPressed()
    },
    sending: <T extends Sent>(message: T, tree: Tree, send: (message: T) => Promise<Errors>): Promise<Errors> => {
      if (!carried || message.method === 'get') return send(message)
      if (!isTouched) return Promise.resolve(REFUSED)
      return withFiles(message, tree, carried, send).then((errors) => {
        if (message.t === 'visit' && !message.background && Object.keys(errors).length === 0) {
          isSaved = true
          changed()
        }
        return errors
      })
    },
    holdsBack: () => carried !== null && !isTouched,
    shown: () => (isSaved ? null : carried),
    now: () => carried,
  }
}
