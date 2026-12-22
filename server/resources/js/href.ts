const ACTIVE = /^(https?:|mailto:|tel:|#|\/(?!\/))/i

export function isActiveHref(href: string): boolean {
  return ACTIVE.test(href.trim())
}

export function normalizeHref(input: string): string | null {
  const text = input.trim()
  if (text.length === 0) return null
  if (isActiveHref(text)) return text
  if (/^[\w.+-]+@[\w-]+(\.[\w-]+)+$/.test(text)) return `mailto:${text}`
  if (/^[a-z][a-z0-9+.-]*:/i.test(text)) return null
  return `https://${text}`
}
