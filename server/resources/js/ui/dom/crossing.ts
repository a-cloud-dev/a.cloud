const KNOWN = 5000

let crossings: ReadonlyMap<string, string> = new Map()

export function noteCrossing(address: string, from = ''): void {
  if (crossings.get(address) === from) return
  crossings = new Map([...(crossings.size < KNOWN ? crossings : []), [address, from]])
}

export const fromOf = (address: string): string | undefined => crossings.get(address)
