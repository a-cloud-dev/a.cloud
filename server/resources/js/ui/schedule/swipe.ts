export type Touched = { x: number; y: number; at: number }

const LEAST_PX = 60
const MOST_MS = 500
const FLATNESS = 2

export function swiped(from: Touched, to: Touched): 1 | -1 | null {
  const across = to.x - from.x
  const isFlat = Math.abs(across) > FLATNESS * Math.abs(to.y - from.y)
  if (Math.abs(across) < LEAST_PX || !isFlat || to.at - from.at > MOST_MS) return null
  return across < 0 ? 1 : -1
}
