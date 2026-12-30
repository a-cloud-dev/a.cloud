import type { BegunFile } from '@a-cloud/ui/begin'
import type { Errors, GuestMessage, Json } from '@a-cloud/ui/protocol'
import type { BegunFileView } from '@/types/api'
import { httpApi } from '@/http/client'
import { tNow } from '@/i18n'
import type { RealInput } from '@/ui/dom/realInput'
import type { Carried } from './carried.ts'
import type { Saving } from './saving.ts'

export type Sent = Extract<GuestMessage, { t: 'visit' | 'call' }>
type Data = Record<string, Json>
type Opening = { carried: Carried; files: ReadonlyMap<string, BegunFile>; given: ReadonlyMap<string, string> }
type Press = { at: number; submits: boolean; shown: ReadonlySet<string>; input: RealInput }
type Handed = { opening: Opening; answers: readonly { ref: string; file: BegunFileView }[] }

const PRESS_LASTS_MS = 30_000

const swapped = (value: Json, given: ReadonlyMap<string, string>): Json => {
  if (typeof value === 'string') return given.get(value) ?? value
  if (Array.isArray(value)) return value.map((one) => swapped(one, given))
  return typeof value === 'object' && value !== null ? swappedIn(value, given) : value
}

const swappedIn = (data: Data, given: ReadonlyMap<string, string>): Data => Object.fromEntries(Object.entries(data).map(([name, value]) => [name, swapped(value, given)]))

const isFile = (value: unknown): value is BegunFile => typeof value === 'object' && value !== null && 'id' in value && 'size' in value

const filesOf = ({ message }: Carried): Map<string, BegunFile> =>
  new Map(Object.values(message?.values ?? {}).flatMap((value) => (Array.isArray(value) ? value.filter(isFile).map((file): [string, BegunFile] => [file.id, file]) : [])))

export function createHanding(app: string) {
  let openings: readonly Opening[] = []
  let pressed: Press | null = null
  let used: RealInput | null = null
  let underway: ReadonlyMap<string, Promise<unknown>> = new Map()
  const rows = new Set<() => readonly string[]>()

  const given = (): Map<string, string> => new Map(openings.flatMap((opening) => [...opening.given]))

  const change = (of: Opening, change: (given: Map<string, string>) => Map<string, string>) => {
    openings = openings.map((one) => (one.carried === of.carried ? { ...one, given: change(new Map(one.given)) } : one))
  }

  const handOver = async (opening: Opening, refs: readonly string[]): Promise<Handed> => {
    const { message, nodes, from } = opening.carried
    if (message === null) throw new Error('nothing was begun with files')
    const answer = await httpApi.handOver(app, { what: message.what, nodes: refs.map((ref) => nodes[ref] ?? 0), from: from.app })
    const answers = refs.flatMap((ref, index) => (answer[index] ? [{ ref, file: answer[index] }] : []))
    change(opening, (now) => new Map([...now, ...answers.map(({ ref, file }): [string, string] => [ref, file.id])]))
    return { opening, answers }
  }

  const takeBack = async (handed: readonly Handed[]): Promise<void> => {
    for (const { opening, answers } of handed) {
      const refs = new Set(answers.map(({ ref }) => ref))
      change(opening, (now) => new Map([...now].filter(([ref]) => !refs.has(ref))))
      const fresh = answers.map(({ file }) => file).filter(({ isNew }) => isNew)
      if (fresh.length === 0) continue
      const [links, copies] = [fresh.filter(({ isCopy }) => !isCopy).map(({ id }) => Number(id)), fresh.filter(({ isCopy }) => isCopy).map(({ id }) => id)]
      await httpApi.takeBackBegun(app, { links, copies }).catch((cause: unknown) => console.warn(`plugin ${app}: files were not taken back: ${String(cause)}`))
    }
  }

  const passed = (): Press | null => {
    const press = pressed
    pressed = null
    if (press === null) return null
    used = press.input
    return performance.now() - press.at < PRESS_LASTS_MS ? press : null
  }

  const handAll = async (wanted: ReadonlySet<string>): Promise<readonly Handed[]> => {
    const parts = openings.map((opening) => ({ opening, refs: [...opening.files.keys()].filter((ref) => wanted.has(ref)) })).filter(({ refs }) => refs.length > 0)
    const settled = await Promise.allSettled(parts.map(({ opening, refs }) => handOver(opening, refs)))
    const handed = settled.flatMap((one) => (one.status === 'fulfilled' ? [one.value] : []))
    const failed = settled.find((one) => one.status === 'rejected')
    if (!failed) return handed
    await takeBack(handed)
    throw failed.reason
  }

  const namedIn = (message: Sent): string[] => {
    const written = JSON.stringify([message.data ?? null, message.files ?? []])
    return openings.flatMap(({ files }) => [...files.keys()]).filter((ref) => written.includes(`"${ref}"`))
  }

  const inTurn = async (refs: readonly string[], run: () => Promise<Errors>): Promise<Errors> => {
    const before = refs.flatMap((ref) => underway.get(ref) ?? [])
    const running = before.length > 0 ? Promise.allSettled(before).then(run) : run()
    underway = new Map([...underway, ...refs.map((ref): [string, Promise<unknown>] => [ref, running])])
    try {
      return await running
    } finally {
      underway = new Map([...underway].filter(([, one]) => one !== running))
    }
  }

  const sending = <T extends Sent>(message: T, send: (message: T) => Promise<Errors>): Promise<Errors> => {
    const named = namedIn(message)
    return named.length === 0 ? send(message) : inTurn(named, () => sendWith(named, message, send))
  }

  const sendWith = async <T extends Sent>(named: readonly string[], message: T, send: (message: T) => Promise<Errors>): Promise<Errors> => {
    const before = given()
    const wanted = named.filter((ref) => !before.has(ref))
    let handed: readonly Handed[] = []
    if (wanted.length > 0) {
      const press = 'background' in message && message.background ? null : passed()
      try {
        if (!press || !wanted.every((ref) => press.shown.has(ref))) throw new Error('files are handed over once with a press that saves, while BegunFiles shows them')
        handed = await handAll(new Set(wanted))
      } catch (cause) {
        console.warn(`plugin ${app}: ${String(cause)}`)
        return { files: tNow('begin.refused') }
      }
    }
    const now = given()
    try {
      const errors = await send({ ...message, data: message.data && swappedIn(message.data, now), files: message.files?.map((id) => now.get(id) ?? id) })
      if (Object.keys(errors).length > 0) await takeBack(handed)
      return errors
    } catch (cause) {
      await takeBack(handed)
      throw cause
    }
  }

  return {
    add: (carried: Carried) => {
      openings = [...openings, { carried, files: filesOf(carried), given: new Map() }]
    },
    isEmpty: () => openings.length === 0,
    file: (ref: string): BegunFile | undefined => openings.map(({ files }) => files.get(ref)).find((file) => file !== undefined),
    whatOf: (ref: string): string | undefined => openings.find(({ files }) => files.has(ref))?.carried.message?.what,
    rows: {
      attach: (shown: () => readonly string[]) => {
        rows.add(shown)
        return () => void rows.delete(shown)
      },
    },
    pressed: (saving: Saving, input: RealInput) => {
      if (saving === null) {
        if (pressed && input !== pressed.input && !(pressed.submits && input.typed)) pressed = null
      } else if (input !== used) pressed = { at: performance.now(), submits: saving === 'submits', shown: new Set([...rows].flatMap((shown) => shown())), input }
    },
    sending,
    end: () => {
      openings = []
      pressed = null
    },
  }
}
