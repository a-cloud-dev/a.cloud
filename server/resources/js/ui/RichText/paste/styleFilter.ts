const ALLOWED = new Set(['color', 'background-color', 'background', 'font-weight', 'font-style', 'text-decoration', 'text-decoration-line', 'font-size', 'font-family', 'text-align', 'vertical-align', 'margin-left', 'text-indent', 'line-height', 'margin-top', 'margin-bottom'])

const SAFE_VALUE = /^[#\w\s.,%()'"/-]+$/
const COLOR_FUNCTION = /^(rgb|rgba|hsl|hsla)\(/i

function safeValue(property: string, value: string): boolean {
  const lower = value.toLowerCase()
  if (lower.includes('url(') || lower.includes('expression') || lower.includes('javascript') || lower.includes('\\') || lower.includes('@import')) return false
  if (!SAFE_VALUE.test(value)) return false
  if (lower.includes('(') && !COLOR_FUNCTION.test(lower) && property !== 'font-family') return false
  return true
}

export function filterStyle(style: string): string {
  const kept: string[] = []
  for (const declaration of style.split(';')) {
    const colon = declaration.indexOf(':')
    if (colon < 0) continue
    const property = declaration.slice(0, colon).trim().toLowerCase()
    const value = declaration.slice(colon + 1).trim()
    if (!ALLOWED.has(property) || value.length === 0 || !safeValue(property, value)) continue
    kept.push(`${property}:${value}`)
  }
  return kept.join(';')
}

type MsoList = { level: number }

export function msoList(style: string): MsoList | null {
  const match = /mso-list:\s*(?!Ignore)\S+\s+level(\d+)/i.exec(style)
  return match ? { level: Math.max(1, Number(match[1])) } : null
}

export function dataImageAllowed(src: string, maxBytes: number): boolean {
  const match = /^data:image\/(png|jpeg|gif|webp);base64,([A-Za-z0-9+/=]+)$/.exec(src)
  if (!match) return false
  return Math.floor(((match[2]?.length ?? 0) * 3) / 4) <= maxBytes
}
