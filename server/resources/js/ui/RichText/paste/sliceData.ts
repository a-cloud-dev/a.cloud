const SLICE = /^(\d{1,2} \d{1,2}(?: -\d{1,2})?) (\[.*\])$/
const WRAPPERS: readonly unknown[] = ['paragraph', 'heading', 'codeBlock', 'panel', 'expand', 'table', 'tableRow', 'tableCell']

function parsed(json: string): unknown {
  try {
    return JSON.parse(json)
  } catch {
    return null
  }
}

export function safeSlice(value: string): string | null {
  const [, open, json] = SLICE.exec(value) ?? []
  const context = json === undefined ? null : parsed(json)
  if (open === undefined || !Array.isArray(context)) return null
  if (!context.every((entry, index) => index % 2 === 1 || WRAPPERS.includes(entry))) return null
  return `${open} ${JSON.stringify(context.map((entry: unknown, index) => (index % 2 === 0 ? entry : null)))}`
}
