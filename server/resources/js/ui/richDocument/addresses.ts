const OUTSIDE = /^(https?:\/\/|mailto:|tel:)/i
const OWN_PATH = /^\/(?![/\\])/

export function safeLink(address: string | null | undefined): string | null {
  const text = address?.trim() ?? ''
  return OUTSIDE.test(text) ? text : null
}

export function ownPath(address: string | null | undefined): string | null {
  return address && OWN_PATH.test(address) ? address : null
}

export function proxied(proxy: string, address: string): string | null {
  const path = ownPath(proxy)
  if (!path || !/^https?:\/\//i.test(address)) return null
  return `${path}${path.includes('?') ? '&' : '?'}src=${encodeURIComponent(address)}`
}
