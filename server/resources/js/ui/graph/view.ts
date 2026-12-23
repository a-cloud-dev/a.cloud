import { HEIGHT, WIDTH, type Place, type View } from './types'

const ROOM = 48
const MIN = 0.3
const MAX = 2
const AROUND = 192
const SHORTEST = 320
const TALLEST = 640

type Size = { width: number; height: number }

export function tallness(places: Iterable<Place>): number {
  const ys = [...places].map((place) => place.y)
  const high = ys.length === 0 ? 0 : Math.max(...ys) + HEIGHT - Math.min(...ys)
  return Math.min(TALLEST, Math.max(SHORTEST, high + AROUND))
}

export function fitted(places: Iterable<Place>, { width, height }: Size): View {
  const all = [...places]
  if (all.length === 0) return { x: width / 2 - WIDTH / 2, y: height / 2 - HEIGHT / 2, k: 1 }
  const xs = all.map((place) => place.x)
  const ys = all.map((place) => place.y)
  const [left, top] = [Math.min(...xs), Math.min(...ys)]
  const [wide, high] = [Math.max(...xs) + WIDTH - left, Math.max(...ys) + HEIGHT - top]
  const k = Math.max(MIN, Math.min(1, (width - ROOM * 2) / wide, (height - ROOM * 2) / high))
  return { x: Math.round((width - wide * k) / 2 - left * k), y: Math.round((height - high * k) / 2 - top * k), k }
}

export function zoomed(view: View, at: Place, factor: number): View {
  const k = Math.max(MIN, Math.min(MAX, view.k * factor))
  return { x: at.x - ((at.x - view.x) / view.k) * k, y: at.y - ((at.y - view.y) / view.k) * k, k }
}

export const inGraph = (view: View, at: Place): Place => ({ x: (at.x - view.x) / view.k, y: (at.y - view.y) / view.k })

export function revealed(view: View, place: Place, { width, height }: Size): View {
  const shift = (start: number, length: number, size: number) => (start < 8 ? 8 - start : start + length > size - 8 ? Math.max(8 - start, size - 8 - start - length) : 0)
  const x = shift(view.x + place.x * view.k, WIDTH * view.k, width)
  const y = shift(view.y + place.y * view.k, HEIGHT * view.k, height)
  return x === 0 && y === 0 ? view : { ...view, x: view.x + x, y: view.y + y }
}
