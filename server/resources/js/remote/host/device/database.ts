import { StoreRefused } from './refused.ts'
import type { Place } from './sealing.ts'

const NAME = 'acloud-device'
const EDITION = 1

export type Kept = Place & { key: CryptoKey; installed: number }
export type Bound = { signIn: string }
export type Usage = { bytes: number; count: number }
type Part = 'stores' | 'bound' | 'usage' | 'values' | 'about'
export const PARTS: Part[] = ['stores', 'bound', 'usage', 'values', 'about']
const OF_A_STORE: Part[] = ['stores', 'bound', 'usage', 'values']
export const PRESENT = 'present'

export type Parts = (name: Part) => IDBObjectStore

let opening: Promise<IDBDatabase> | null = null

const forget = () => {
  opening = null
}

function open(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const refuse = (why?: DOMException | null) => reject(new StoreRefused('unavailable', why?.message))
    const request = indexedDB.open(NAME, EDITION)
    request.onupgradeneeded = () => PARTS.forEach((part) => request.result.createObjectStore(part))
    request.onblocked = () => refuse()
    request.onerror = () => refuse(request.error)
    request.onsuccess = () => {
      const database = request.result
      database.onclose = forget
      database.onversionchange = () => {
        forget()
        database.close()
      }
      resolve(database)
    }
  })
}

function database(): Promise<IDBDatabase> {
  if (typeof indexedDB === 'undefined' || !crypto.subtle || !navigator.locks) return Promise.reject(new StoreRefused('unavailable', 'this browser keeps nothing here'))
  opening ??= open().catch((reason: unknown) => {
    forget()
    throw reason
  })
  return opening
}

const failed = (why: DOMException | null) => new StoreRefused(why?.name === 'QuotaExceededError' ? 'full' : 'unavailable', why?.message)

function start(on: IDBDatabase, parts: Part[], mode: IDBTransactionMode): IDBTransaction {
  try {
    return on.transaction(parts, mode, { durability: 'strict' })
  } catch (cause) {
    forget()
    throw failed(cause instanceof DOMException ? cause : null)
  }
}

export async function atOnce<Answer>(parts: Part[], mode: IDBTransactionMode, work: (part: Parts) => Answer): Promise<Answer> {
  const transaction = start(await database(), parts, mode)
  return new Promise((resolve, reject) => {
    transaction.onabort = () => reject(failed(transaction.error))
    try {
      const answer = work((name) => transaction.objectStore(name))
      transaction.oncomplete = () => resolve(answer)
      transaction.commit()
    } catch (cause) {
      transaction.abort()
      reject(failed(cause instanceof DOMException ? cause : null))
    }
  })
}

export async function reread<Found extends Record<string, IDBRequest>, Answer>(parts: Part[], read: (part: Parts) => Found, write: (found: Found, part: Parts) => Answer): Promise<Answer> {
  const transaction = start(await database(), parts, 'readwrite')
  const part: Parts = (name) => transaction.objectStore(name)
  return new Promise((resolve, reject) => {
    transaction.onabort = () => reject(failed(transaction.error))
    const found = read(part)
    const last = Object.values(found).at(-1)
    if (!last) return transaction.abort()
    last.onsuccess = () => {
      try {
        const answer = write(found, part)
        transaction.oncomplete = () => resolve(answer)
        transaction.commit()
      } catch (cause) {
        transaction.abort()
        reject(failed(cause instanceof DOMException ? cause : null))
      }
    }
  })
}

export const after = (key: IDBValidKey[]) => IDBKeyRange.bound(key, [...key, []])

export const storeKey = ({ person, app }: Omit<Place, 'epoch'>) => [person, app]
export const usageKey = ({ person, app, epoch }: Place) => [person, app, epoch]
export const valueKey = ({ person, app, epoch }: Place, name: string) => [person, app, epoch, name]
export const valuesOf = ({ person, app, epoch }: Place) => after([person, app, epoch])
export const leftKey = (person: number) => ['left', person]
export const saidKey = ({ person, app, epoch }: Place) => ['said', person, app, epoch]
export const saidOf = (person: number, ...app: string[]) => after(['said', person, ...app])

export function clearStore(part: Parts, place: Omit<Place, 'epoch'>): void {
  for (const name of OF_A_STORE) part(name).delete(after(storeKey(place)))
  part('about').delete(saidOf(place.person, place.app))
}

export function clearPerson(part: Parts, person: number): void {
  for (const name of OF_A_STORE) part(name).delete(after([person]))
  part('about').delete(saidOf(person))
  part('about').put(crypto.randomUUID(), leftKey(person))
}
