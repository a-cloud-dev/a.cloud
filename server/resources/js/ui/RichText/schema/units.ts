export const PX_PER_PT = 96 / 72

export const pt = (value: number): string => `${value}pt`

export function newId(): string {
  return `n_${crypto.randomUUID().replaceAll('-', '').slice(0, 12)}`
}
