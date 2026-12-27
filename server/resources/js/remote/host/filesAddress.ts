export function filesAddress(node: number, name: string): string {
  return `/files/search?${new URLSearchParams({ q: name, open: String(node) }).toString()}`
}
