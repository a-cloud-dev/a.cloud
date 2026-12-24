const LETTER = /[A-Z0-9]/g

export function tipCodes(wanted: readonly string[]): string[] {
  const names = wanted.map((name) => (name.toUpperCase().match(LETTER) ?? ['X']).join(''))
  const firsts = names.map((name) => name.slice(0, 1))
  const alone = (code: string) => firsts.filter((first) => first === code).length === 1
  const taken = new Set<string>()
  return wanted.map((given, index) => {
    const name = names[index] ?? 'X'
    const own = given.length <= 3 && given === given.toUpperCase()
    const first = name.slice(0, 1)
    const candidates = [...(own && (name.length > 1 || alone(first)) ? [name] : []), ...(alone(first) ? [first] : []), ...[...name.slice(1)].map((next) => first + next), ...Array.from({ length: 99 }, (_, at) => `${first}${at + 1}`), ...Array.from({ length: 99 }, (_, at) => `Z${at + 1}`)]
    const code = candidates.find((candidate) => [...taken].every((other) => !other.startsWith(candidate) && !candidate.startsWith(other))) ?? first + index
    taken.add(code)
    return code
  })
}
