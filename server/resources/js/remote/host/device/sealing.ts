import { StoreRefused } from './refused.ts'

const EDITION = 1
const IV_BYTES = 12
const TAG_BYTES = 16

export type Place = { person: number; app: string; epoch: string }
export type Sealed = { iv: Uint8Array<ArrayBuffer>; bytes: ArrayBuffer }

const boundTo = ({ person, app, epoch }: Place, name: string) => new TextEncoder().encode(JSON.stringify([EDITION, person, app, epoch, name]))

export const newKey = (): Promise<CryptoKey> => crypto.subtle.generateKey({ name: 'AES-GCM', length: 256 }, false, ['encrypt', 'decrypt'])

export async function seal(key: CryptoKey, place: Place, name: string, bytes: Uint8Array<ArrayBuffer>): Promise<Sealed> {
  const iv = crypto.getRandomValues(new Uint8Array(IV_BYTES))
  return { iv, bytes: await crypto.subtle.encrypt({ name: 'AES-GCM', iv, additionalData: boundTo(place, name) }, key, bytes) }
}

export async function unseal(key: CryptoKey, place: Place, name: string, sealed: Sealed): Promise<ArrayBuffer> {
  try {
    return await crypto.subtle.decrypt({ name: 'AES-GCM', iv: sealed.iv, additionalData: boundTo(place, name) }, key, sealed.bytes)
  } catch {
    throw new StoreRefused('damaged')
  }
}

export const sizeOf = (name: string, bytes: number): number => name.length + bytes
export const sizeOfSealed = (name: string, { bytes }: Sealed): number => sizeOf(name, bytes.byteLength - TAG_BYTES)
