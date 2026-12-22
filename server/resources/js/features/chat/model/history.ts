export const WINDOW_STEP = 160
export const WINDOW_MAX = 1000

export function widerWindow(current: number): number {
  return Math.min(current + WINDOW_STEP, WINDOW_MAX)
}

export function canLoadEarlier(hasMore: boolean, window: number): boolean {
  return hasMore && window < WINDOW_MAX
}

export function sinceOf(date: string): number | null {
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(date)
  if (!match) return null
  const [, year, month, day] = match
  const at = new Date(Number(year), Number(month) - 1, Number(day)).getTime()
  return Number.isNaN(at) ? null : at
}
