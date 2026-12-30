import { heldAddress } from './address'

const KNOWN = 5000

export const ASSISTANT = ':assistant'
export const FILES = ':files'

let crossings: ReadonlyMap<string, string> = new Map()

export function noteCrossing(address: string, from = ''): void {
  const place = heldAddress(address)
  if (crossings.get(place) === from) return
  crossings = new Map([...(crossings.size < KNOWN ? crossings : []), [place, from]])
}

export const fromOf = (address: string): string | undefined => crossings.get(heldAddress(address))
