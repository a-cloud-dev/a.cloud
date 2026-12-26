import type { Translator } from '.'

const BROWSERS: ReadonlyArray<readonly [RegExp, string]> = [
  [/Edg\//, 'Edge'],
  [/OPR\/|Opera/, 'Opera'],
  [/Firefox\//, 'Firefox'],
  [/Chrome\/|CriOS\//, 'Chrome'],
  [/Safari\//, 'Safari'],
]

const SYSTEMS: ReadonlyArray<readonly [RegExp, string]> = [
  [/iPhone|iPad|iOS/, 'iOS'],
  [/Android/, 'Android'],
  [/Windows/, 'Windows'],
  [/Mac OS X|Macintosh/, 'macOS'],
  [/Linux|X11/, 'Linux'],
]

const find = (table: ReadonlyArray<readonly [RegExp, string]>, text: string): string | null => table.find(([pattern]) => pattern.test(text))?.[1] ?? null

type Device = { browser: string | null; system: string | null; client: string | null }

export function parseDevice(agent: string): Device {
  const browser = find(BROWSERS, agent)
  const system = find(SYSTEMS, agent)
  const client = browser ? null : (agent.split('/')[0]?.trim() || null)
  return { browser, system, client }
}

export function deviceLabel(t: Translator, agent: string): string | null {
  const { browser, system, client } = parseDevice(agent)
  if (browser && system) return t('device.browserOn', { browser, system })
  return browser ?? client
}

export function isMobileDevice(agent: string): boolean {
  return /iPhone|Android|Mobile/.test(agent)
}
