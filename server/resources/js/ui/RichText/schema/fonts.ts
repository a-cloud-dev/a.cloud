type Known = { name: string; css: string; generic: 'sans-serif' | 'serif' | 'monospace' }

const KNOWN: readonly Known[] = [
  { name: 'Arial', css: 'Arimo', generic: 'sans-serif' },
  { name: 'Helvetica', css: 'Arimo', generic: 'sans-serif' },
  { name: 'Times New Roman', css: 'Tinos', generic: 'serif' },
  { name: 'Courier New', css: 'Cousine', generic: 'monospace' },
  { name: 'Calibri', css: 'Carlito', generic: 'sans-serif' },
  { name: 'Cambria', css: 'Caladea', generic: 'serif' },
]

const SERIF_HINT = /serif|roman|georgia|garamond|palatino|book|century|minion|merriweather|cambria|times/i
const MONO_HINT = /mono|courier|consolas|menlo|code|typewriter/i

export function fontStack(name: string | null | undefined): string {
  const wanted = name?.trim()
  if (!wanted) return "'Arimo', Arial, sans-serif"
  const known = KNOWN.find((entry) => entry.name.toLowerCase() === wanted.toLowerCase())
  const quoted = `'${wanted.replaceAll("'", '')}'`
  if (known) return `${quoted}, '${known.css}', ${known.generic}`
  if (/^roboto$/i.test(wanted)) return `${quoted}, 'Roboto Variable', sans-serif`
  if (/^inter$/i.test(wanted)) return `${quoted}, 'Inter Variable', sans-serif`
  const generic = MONO_HINT.test(wanted) ? 'monospace' : SERIF_HINT.test(wanted) ? 'serif' : 'sans-serif'
  const fallback = generic === 'serif' ? 'Tinos' : generic === 'monospace' ? 'Cousine' : 'Arimo'
  return `${quoted}, '${fallback}', ${generic}`
}
