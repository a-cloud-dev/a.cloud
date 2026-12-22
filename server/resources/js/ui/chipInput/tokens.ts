export function chipQuery(text: string): string {
  return text.split(/[,;]/).pop()?.trim() ?? ''
}

export function withChip(text: string, chip: string): string {
  const cut = Math.max(text.lastIndexOf(','), text.lastIndexOf(';'))
  const head = cut === -1 ? '' : `${text.slice(0, cut + 1)} `
  return `${head}${chip}, `
}
