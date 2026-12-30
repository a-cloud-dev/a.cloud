export const placeNow = (): string => `${window.location.pathname}${window.location.search}`

export function isAddressUnder(prefix: string): boolean {
  return window.location.pathname.startsWith(prefix)
}

export function cameFrom(): URL | null {
  if (window.document.referrer === '') return null
  const before = new URL(window.document.referrer)
  return before.origin === window.location.origin ? before : null
}

export function ownAddress(address: string): string | null {
  const url = URL.canParse(address) ? new URL(address) : null
  return url?.origin === window.location.origin ? `${url.pathname}${url.search}${url.hash}` : null
}
