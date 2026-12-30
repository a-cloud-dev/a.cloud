export const placeNow = (): string => `${window.location.pathname}${window.location.search}`

export function isAddressUnder(prefix: string): boolean {
  return window.location.pathname.startsWith(prefix)
}

export function cameFrom(): URL | null {
  if (window.document.referrer === '') return null
  const before = new URL(window.document.referrer)
  return before.origin === window.location.origin ? before : null
}

const IN_APP = /^\/apps\/([^/?#]+)/
const APP_NAME = /^[a-z][a-z0-9-]{0,63}$/

function decoded(text: string): string {
  try {
    return decodeURIComponent(text)
  } catch {
    return text
  }
}

export function appOf(pathname: string): string | null {
  const name = decoded(IN_APP.exec(pathname)?.[1] ?? '')
  return APP_NAME.test(name) ? name : null
}

const written = ({ pathname, search, hash }: URL): string => {
  const app = appOf(pathname)
  return `${app === null ? pathname : pathname.replace(IN_APP, `/apps/${app}`)}${search}${hash}`
}

export function ownAddress(address: string): string | null {
  if (!URL.canParse(address) && !/^[/\\]{2}/.test(address)) return null
  const url = new URL(address, window.location.origin)
  return /^https?:$/.test(url.protocol) && url.host === window.location.host ? written(url) : null
}

export function insideApps(href: string): string | null {
  const inside = ownAddress(/^\/(?![/\\])/.test(href) ? `${window.location.origin}${href}` : href)
  return inside !== null && appOf(inside) !== null ? inside : null
}

export function heldAddress(address: string): string {
  const url = new URL(address, window.location.origin)
  return `${url.pathname}${url.search}`
}
