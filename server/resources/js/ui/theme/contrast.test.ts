import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { describe, expect, test } from 'vitest'
import { ENTRY_FILL, ENTRY_GROUND, ENTRY_PAST, ENTRY_STROKE, TICK_LINE } from './entryFill'
import { AVATAR_BG, AVATAR_SHADE, AVATAR_SIGNALS, SIGNAL_DARK, SIGNAL_LIGHT, type Signal } from './signal'

const TEXT = 4.5

const sheet = readFileSync(fileURLToPath(new URL('../../../css/tokens.css', import.meta.url)), 'utf8')

const block = (selector: string): Map<string, string> => {
  const start = sheet.indexOf(selector)
  const body = sheet.slice(start, sheet.indexOf('}', start))
  return new Map([...body.matchAll(/--([a-z-]+):\s*(#[0-9a-f]{6})/g)].map((match) => [match[1] ?? '', match[2] ?? '']))
}

const channels = (hex: string) => [1, 3, 5].map((at) => Number.parseInt(hex.slice(at, at + 2), 16) / 255)

const luminance = (rgb: readonly number[]) =>
  rgb.map((part) => (part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4)).reduce((sum, part, at) => sum + part * ([0.2126, 0.7152, 0.0722][at] ?? 0), 0)

const ratio = (first: readonly number[], second: readonly number[]) => {
  const [high = 0, low = 0] = [luminance(first), luminance(second)].sort((a, b) => b - a)
  return (high + 0.05) / (low + 0.05)
}

const SURFACES = ['background', 'sidebar', 'card', 'popover', 'muted', 'accent']

const PAIRS: readonly (readonly [string, string])[] = [
  ...['foreground', 'muted-foreground', 'subtle-foreground'].flatMap((text) => SURFACES.map((surface) => [text, surface] as const)),
  ['primary', 'background'],
  ['primary', 'sidebar'],
  ['destructive', 'background'],
  ['primary-foreground', 'primary'],
  ['primary-foreground', 'primary-hover'],
  ['destructive-foreground', 'destructive'],
  ['destructive-foreground', 'destructive-hover'],
  ['selected-foreground', 'selected'],
  ['subtle-foreground', 'selected'],
]

describe.each([
  ['light', ':root'],
  ['dark', '.dark,'],
])('%s theme', (_, selector) => {
  const tokens = block(selector)

  test.each(PAIRS)('%s on %s is readable', (text, surface) => {
    expect(ratio(channels(tokens.get(text) ?? ''), channels(tokens.get(surface) ?? ''))).toBeGreaterThanOrEqual(TEXT)
  })
})

describe('initials on an avatar', () => {
  test.each(AVATAR_SIGNALS)('%s is readable in both themes', (signal) => {
    const shade = AVATAR_BG[signal].includes(`black_${AVATAR_SHADE * 100}%`) ? AVATAR_SHADE : 0
    const shaded = channels(SIGNAL_LIGHT[signal]).map((part) => part * (1 - shade))
    expect(ratio(shaded, channels('#ffffff'))).toBeGreaterThanOrEqual(TEXT)
    expect(ratio(channels(SIGNAL_DARK[signal]), channels(block('.dark,').get('background') ?? ''))).toBeGreaterThanOrEqual(TEXT)
  })
})

const SIGNALS: readonly Signal[] = ['gray', 'amber', 'indigo', 'green', 'blue', 'red', 'violet', 'orange', 'teal', 'pink']
const shareOf = (classes: string, name: string) => Number(new RegExp(`${name}_(\\d+)%`).exec(classes)?.[1] ?? 0) / 100
const mixed = (colour: readonly number[], into: readonly number[], share: number) => colour.map((part, at) => part * (1 - share) + (into[at] ?? 0) * share)

test.each(SIGNALS)('a part of a ring has the %s of an entry of a calendar', (signal) => {
  expect(ENTRY_STROKE[signal]).toBe(ENTRY_GROUND[signal].replaceAll('bg-', 'stroke-'))
})

describe('text on an entry of a calendar', () => {
  test.each(SIGNALS)('%s is readable in both themes, also when it is over', (signal) => {
    const [light, dark] = [block(':root'), block('.dark,')].map((tokens) => ({ text: channels(tokens.get('foreground') ?? ''), ground: channels(tokens.get('background') ?? '') }))
    if (!light || !dark) throw new Error('no themes')
    const fill = ENTRY_FILL[signal]
    const past = shareOf(ENTRY_PAST[signal], '--background\\)')
    expect(ratio(fill.includes('text-white') ? [1, 1, 1] : light.text, mixed(channels(SIGNAL_LIGHT[signal]), [0, 0, 0], shareOf(fill, 'black')))).toBeGreaterThanOrEqual(TEXT)
    expect(ratio(dark.ground, channels(SIGNAL_DARK[signal]))).toBeGreaterThanOrEqual(TEXT)
    expect(ratio(light.text, mixed(channels(SIGNAL_LIGHT[signal]), light.ground, past))).toBeGreaterThanOrEqual(TEXT)
    expect(ratio(dark.text, mixed(channels(SIGNAL_DARK[signal]), dark.ground, past))).toBeGreaterThanOrEqual(TEXT)
  })
})

const MARK = 3

describe('a tick in the colour of a calendar', () => {
  test.each(SIGNALS)('%s shows its mark, and its box while it is empty, in both themes', (signal) => {
    const [light, dark] = [block(':root'), block('.dark,')]
    const fill = ENTRY_FILL[signal]
    const mark = fill.includes('text-white') ? [1, 1, 1] : channels(light.get('foreground') ?? '')
    expect(ratio(mark, mixed(channels(SIGNAL_LIGHT[signal]), [0, 0, 0], shareOf(fill, 'black')))).toBeGreaterThanOrEqual(MARK)
    expect(ratio(channels(dark.get('background') ?? ''), channels(SIGNAL_DARK[signal]))).toBeGreaterThanOrEqual(MARK)
    expect(ratio(channels(light.get('sidebar') ?? ''), mixed(channels(SIGNAL_LIGHT[signal]), [0, 0, 0], shareOf(TICK_LINE[signal], 'black')))).toBeGreaterThanOrEqual(MARK)
    expect(ratio(channels(dark.get('sidebar') ?? ''), channels(SIGNAL_DARK[signal]))).toBeGreaterThanOrEqual(MARK)
  })
})
