export function accepts(accept: string | undefined, file: { name: string; type: string }): boolean {
  const wanted = (accept ?? '').split(',').map((entry) => entry.trim().toLowerCase()).filter((entry) => entry !== '')
  const name = file.name.toLowerCase()
  const type = file.type.toLowerCase()
  return wanted.length === 0 || wanted.some((entry) => (entry.startsWith('.') ? name.endsWith(entry) : entry.endsWith('/*') ? type.startsWith(entry.slice(0, -1)) : type === entry))
}
