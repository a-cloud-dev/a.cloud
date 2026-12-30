import type { BegunFile } from '@a-cloud/ui/begin'
import type { Errors, GuestMessage, Json } from '@a-cloud/ui/protocol'
import type { BegunFileView } from '@/types/api'
import { httpApi } from '@/http/client'
import { tNow } from '@/i18n'
import type { Carried } from './carried.ts'
import type { Saving } from './saving.ts'

export type Sent = Extract<GuestMessage, { t: 'visit' | 'call' }>
type Data = Record<string, Json>
type Opening = { carried: Carried; files: ReadonlyMap<string, BegunFile>; given: ReadonlyMap<string, string> }
type Handed = { opening: Opening; answers: readonly { ref: string; file: BegunFileView }[] }

const SAVE_LASTS_MS = 10_000
const SENDS_WITHIN_MS = 1000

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
  let saved: { at: number; last: number; submits: boolean; shown: ReadonlySet<string> } | null = null
  let running: ReadonlySet<symbol> = new Set()
  let awaited: ReadonlySet<symbol> = new Set()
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

  const isSaving = (): boolean => {
    if (saved === null || performance.now() - saved.at >= SAVE_LASTS_MS) return false
    return saved.submits || awaited.size > 0 || performance.now() - saved.last < SENDS_WITHIN_MS
  }

  const mayHand = (refs: readonly string[]): boolean => isSaving() && refs.every((ref) => saved?.shown.has(ref))

  const without = (all: ReadonlySet<symbol>, one: symbol): ReadonlySet<symbol> => new Set([...all].filter((other) => other !== one))

  const followed = async <T>(send: () => Promise<T>): Promise<T> => {
    const mine = Symbol('request')
    running = new Set([...running, mine])
    if (isSaving()) awaited = new Set([...awaited, mine])
    try {
      return await send()
    } finally {
      if (saved && awaited.has(mine)) saved = { ...saved, last: performance.now() }
      running = without(running, mine)
      awaited = without(awaited, mine)
    }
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

  const sending = async <T extends Sent>(message: T, send: (message: T) => Promise<Errors>): Promise<Errors> => {
    const written = JSON.stringify([message.data ?? null, message.files ?? []])
    const before = given()
    const wanted = openings.flatMap(({ files }) => [...files.keys()]).filter((ref) => !before.has(ref) && written.includes(`"${ref}"`))
    let handed: readonly Handed[] = []
    if (wanted.length > 0) {
      try {
        if (!mayHand(wanted)) throw new Error('files are handed over by a press on a button, while BegunFiles shows them')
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
    pressed: (saving: Saving) => {
      const now = performance.now()
      saved = saving && { at: now, last: now, submits: saving === 'submits', shown: new Set([...rows].flatMap((shown) => shown())) }
      awaited = saving ? running : new Set()
    },
    followed,
    sending,
    end: () => {
      openings = []
      saved = null
      awaited = new Set()
    },
  }
}
