import { VISIT_WINDOW_MS } from '../limits.ts'

export function within(times: number[], limit: number): number[] | null {
  const now = performance.now()
  const recent = [...times.filter((at) => now - at < VISIT_WINDOW_MS), now]
  return recent.length > limit ? null : recent
}
