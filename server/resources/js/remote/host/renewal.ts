const asked = new Set<string>()

export function renewOnce(edition: string, load: () => void): void {
  if (asked.has(edition)) return
  asked.add(edition)
  load()
}
