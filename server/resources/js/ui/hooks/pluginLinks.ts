const PAGES: readonly RegExp[] = [
  /^\/(home|files|calendar|contacts|mail|chat|projects|wiki|search)$/,
  /^\/files\/(home|recent|starred|shared|trash|search)$/,
  /^\/files\/folders\/\d+$/,
  /^\/files\/\d+\/edit\/[a-z0-9_-]+$/,
  /^\/office\/\d+$/,
  /^\/apps\/[a-z0-9_-]+(\/[A-Za-z0-9_~.-]+)*\/?$/,
  /^\/wiki\/(spaces|pages)\/\d+$/,
  /^\/projects\/[A-Za-z0-9_-]+\/(board|backlog|issues(\/[A-Za-z0-9-]+)?)$/,
  /^\/mail\/folders\/\d+$/,
]

const ORIGIN = 'http://plugin.invalid'

function isAmbiguous(char: string): boolean {
  return char === '\\' || char < ' ' || char === '\u007f'
}

export function pluginTarget(href: string): string | null {
  if (!href.startsWith('/') || href.startsWith('//') || [...href].some(isAmbiguous)) return null
  const url = new URL(href, ORIGIN)
  if (url.origin !== ORIGIN || !PAGES.some((page) => page.test(url.pathname))) return null
  return `${url.pathname}${url.search}${url.hash}`
}

export function pluginAssetUrl(pluginId: string, version: string, entry: string): string | null {
  const parts = [pluginId, version, ...entry.replace(/^\/+/, '').split('/')]
  if (parts.some((part) => part === '' || part === '.' || part === '..' || part.includes('\\'))) return null
  return `/plugin-assets/${parts.map(encodeURIComponent).join('/')}`
}
