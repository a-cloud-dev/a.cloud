export const placeNow = (): string => `${window.location.pathname}${window.location.search}`

export function isAddressUnder(prefix: string): boolean {
  return window.location.pathname.startsWith(prefix)
}
