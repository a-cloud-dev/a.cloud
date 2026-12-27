const MORNING = 450
const BEFORE_NOW = 180

export function openingMinute(now: number | null, open: ReadonlyArray<readonly [number, number]>): number {
  if (now === null) return MORNING
  const isOutside = now < Math.min(...open.map(([from]) => from)) || now >= Math.max(...open.map(([, to]) => to))
  const above = Math.max(0, now - BEFORE_NOW)
  return isOutside ? above : Math.min(MORNING, above)
}
