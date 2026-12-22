export type Rgb = [number, number, number]

export const SURFACE: Record<'light' | 'dark', Rgb> = { light: [255, 255, 255], dark: [29, 30, 33] }

const MIN_CONTRAST = 4.5
const DARK_DROPS_ABOVE = 0.5

export function parseColor(hex: string | null | undefined): Rgb | null {
  const match = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(hex ?? '')
  return match ? [parseInt(match[1], 16), parseInt(match[2], 16), parseInt(match[3], 16)] : null
}

function channel(value: number): number {
  const scaled = value / 255
  return scaled <= 0.03928 ? scaled / 12.92 : ((scaled + 0.055) / 1.055) ** 2.4
}

export function luminance([red, green, blue]: Rgb): number {
  return 0.2126 * channel(red) + 0.7152 * channel(green) + 0.0722 * channel(blue)
}

export function contrast(first: Rgb, second: Rgb): number {
  const [light, dark] = [luminance(first), luminance(second)].sort((a, b) => b - a)
  return (light + 0.05) / (dark + 0.05)
}

export type Paint = { background: Rgb; css: string | undefined }

export function paintBackground(hex: string | null | undefined, inherited: Rgb, theme: 'light' | 'dark'): Paint {
  const wanted = parseColor(hex)
  if (!wanted || (theme === 'dark' && luminance(wanted) > DARK_DROPS_ABOVE)) return { background: inherited, css: undefined }
  return { background: wanted, css: hex ?? undefined }
}

export function readableText(hex: string | null | undefined, background: Rgb): string | undefined {
  const wanted = parseColor(hex)
  return wanted && contrast(wanted, background) >= MIN_CONTRAST ? (hex ?? undefined) : undefined
}
