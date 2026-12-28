const PREFIX = 'acloud_kept_'
const SOME = 'acloud.device'
const YEAR_SECONDS = 365 * 86_400

const nameOf = (person: number, app: string): string => `${PREFIX}${person}_${encodeURIComponent(app)}`

const names = (): string[] => document.cookie.split('; ').map((part) => part.split('=')[0] ?? '')

function write(name: string, value: string, seconds: number): void {
  const secure = location.protocol === 'https:' ? '; secure' : ''
  document.cookie = `${name}=${value}; path=/; max-age=${seconds}; samesite=strict${secure}`
}

export const leavesTrace = (person: number, app: string): boolean => names().includes(nameOf(person, app))

export function leaveTrace(person: number, app: string): void {
  write(nameOf(person, app), '1', YEAR_SECONDS)
  localStorage.setItem(SOME, '1')
}

export const dropTrace = (person: number, app: string): void => write(nameOf(person, app), '', 0)

export function dropTraces(person: number): void {
  for (const name of names()) if (name.startsWith(`${PREFIX}${person}_`)) write(name, '', 0)
}

export const holdsNothing = (): void => localStorage.removeItem(SOME)

export function mayHoldStores(): boolean {
  return names().some((name) => name.startsWith(PREFIX)) || localStorage.getItem(SOME) !== null
}
