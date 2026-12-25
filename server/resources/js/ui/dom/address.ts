export function isAddressUnder(prefix: string): boolean {
  return window.location.pathname.startsWith(prefix)
}
