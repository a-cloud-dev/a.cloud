const PLUGIN_ID = /^[a-z][a-z0-9-]{0,63}$/
const UNSAFE = /[\s\\\p{Cc}]/u
const ENCODED = /%(2e|2f|5c|25|00)/i

export function pluginUrl(plugin: string, path: string, origin: string): string | null {
  if (!PLUGIN_ID.test(plugin) || !path.startsWith('/') || path.startsWith('//') || UNSAFE.test(path)) return null
  const route = path.split(/[?#]/, 1)[0] ?? ''
  if (ENCODED.test(route)) return null
  const base = `/apps/${plugin}`
  const url = new URL(`${base}${path}`, origin)
  if (url.origin !== origin || (url.pathname !== base && !url.pathname.startsWith(`${base}/`))) return null
  const pathname = url.pathname === `${base}/` ? base : url.pathname
  return `${pathname}${url.search}${url.hash}`
}

export const pageOf = (plugin: string, path: string): string | null => pluginUrl(plugin, path, location.origin)
