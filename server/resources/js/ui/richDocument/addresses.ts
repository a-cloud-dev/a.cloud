const OUTSIDE = /^(https?:\/\/|mailto:)/i
const NAMED_HOST = /(?:[\p{L}\p{N}-]+\.)+\p{L}{2,}/u
const OWN_PATH = /^\/(?![/\\])/

export function safeLink(address: string | null | undefined): string | null {
  const text = address?.trim() ?? ''
  return OUTSIDE.test(text) ? text : null
}

export function elsewhere(text: string, link: string): string | null {
  const named = NAMED_HOST.exec(text.toLowerCase())?.[0]
  if (!named) return null
  const target = URL.canParse(link) ? new URL(link) : null
  const host = target ? (target.protocol === 'mailto:' ? target.pathname.split('@').at(-1) : target.hostname) : null
  if (!host) return null
  const bare = (name: string) => name.replace(/^www\./, '')
  const written = URL.canParse(`https://${named}`) ? new URL(`https://${named}`).hostname : named
  return bare(written) === bare(host) ? null : host
}

export function ownPath(address: string | null | undefined): string | null {
  return address && OWN_PATH.test(address) ? address : null
}

export function proxied(proxy: string, address: string): string | null {
  const path = ownPath(proxy)
  if (!path || !/^https?:\/\//i.test(address)) return null
  return `${path}${path.includes('?') ? '&' : '?'}src=${encodeURIComponent(address)}`
}
