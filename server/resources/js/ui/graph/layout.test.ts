import { describe, expect, test } from 'vitest'
import { layout } from './layout'
import { HEIGHT, WIDTH } from './types'

const node = (id: string) => ({ id, label: id })
const edge = (source: string, target: string) => ({ source, target })
const nodes = ['open', 'doing', 'review', 'done'].map(node)
const edges = [edge('open', 'doing'), edge('doing', 'review'), edge('review', 'done'), edge('review', 'doing'), edge('done', 'open')]

const apart = (places: ReadonlyMap<string, { x: number; y: number }>) => {
  const all = [...places.values()]
  return all.every((a, at) => all.slice(at + 1).every((b) => Math.abs(a.x - b.x) >= WIDTH || Math.abs(a.y - b.y) >= HEIGHT))
}

describe('where the states of a graph stand', () => {
  test('states follow their transitions from left to right, also when they go in circles', () => {
    const places = layout(nodes, edges, false)
    const across = nodes.map(({ id }) => places.get(id)?.x ?? NaN)

    expect(across).toEqual([...across].sort((a, b) => a - b))
    expect(new Set(across).size).toBe(4)
    expect(apart(places)).toBe(true)
  })

  test('on a narrow screen they follow from top to bottom', () => {
    const places = layout(nodes, edges, true)

    expect(new Set([...places.values()].map((place) => place.y)).size).toBe(4)
  })

  test('a state with a place keeps it, and the others stay clear of it', () => {
    const places = layout([{ ...node('a'), x: 0, y: 0 }, node('b'), node('c')], [edge('b', 'c')], false)

    expect(places.get('a')).toEqual({ x: 0, y: 0 })
    expect(apart(places)).toBe(true)
  })

  test('the most states there can be are placed at once', () => {
    const many = Array.from({ length: 200 }, (_, at) => node(`${at}`))
    const chain = Array.from({ length: 500 }, (_, at) => edge(`${at % 200}`, `${(at * 7 + 1) % 200}`))

    expect(apart(layout(many, chain, false))).toBe(true)
  })
})
