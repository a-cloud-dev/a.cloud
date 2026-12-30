export type PersonEntry = { id: string; title: string; description?: string; file?: string; typed?: boolean; invalid?: boolean; blocked?: string }

const MOST_ENTRIES = 100
const LONGEST = 500
const SEPARATORS = new Set([',', ';', '\n', '\r', '\t'])
const CLOSERS: Partial<Record<string, string>> = { '"': '"', '<': '>' }

export function splitEntries(text: string): { done: string[]; rest: string } {
  const done: string[] = []
  let part = ''
  let closer = ''
  for (const letter of text) {
    if (closer === '' && SEPARATORS.has(letter)) {
      if (part.trim() !== '') done.push(part.trim())
      part = ''
      continue
    }
    if (letter === closer) closer = ''
    else if (closer === '') closer = CLOSERS[letter] ?? ''
    part += letter
  }
  return { done, rest: part.trimStart() }
}

export const allEntries = (text: string): string[] => {
  const { done, rest } = splitEntries(text)
  return rest.trim() === '' ? done : [...done, rest.trim()]
}

export function typedEntry(text: string, suggestedOnly: boolean): PersonEntry {
  const held = text.slice(0, LONGEST)
  return { id: held, title: held, typed: true, ...(suggestedOnly && { invalid: true }) }
}

const same = (one: string | undefined, other: string) => one?.toLowerCase() === other.toLowerCase()

export const isSameEntry = (one: PersonEntry, other: PersonEntry): boolean =>
  same(one.id, other.id) || (other.typed === true && same(one.description, other.id)) || (one.typed === true && same(other.description, one.id))

export function exactEntry(text: string, people: readonly PersonEntry[]): PersonEntry | undefined {
  return people.find((person) => [person.id, person.title, person.description].some((word) => same(word, text)))
}

export function added(people: readonly PersonEntry[], more: readonly PersonEntry[], most = MOST_ENTRIES): { people: PersonEntry[]; left: string[] } {
  const fresh = more.reduce<PersonEntry[]>((found, entry) => ([...people, ...found].some((held) => isSameEntry(held, entry)) ? found : [...found, entry]), [])
  if (most === 1 && fresh.length > 0) return { people: fresh.slice(-1), left: [] }
  const room = Math.max(0, Math.min(most, MOST_ENTRIES) - people.length)
  return { people: [...people, ...fresh.slice(0, room)], left: fresh.slice(room).map((entry) => entry.title) }
}
