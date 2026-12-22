import { describe, expect, it } from 'vitest'
import { dropMove, rowsOf, stepMove, zoneAt, type TreeNode } from './model'

const node = (key: string, parentKey: string | null, hasChildren = false): TreeNode => ({ key, parentKey, title: key, hasChildren })
const HOME = node('home', null, true)
const NOTES = node('notes', 'home')
const PLANS = node('plans', 'home', true)
const YEAR = node('year', 'plans')
const TEAM = node('team', null, true)
const END = node('end', null)
const NODES = [HOME, NOTES, PLANS, YEAR, TEAM, END]

describe('tree rows', () => {
  it('shows children of open nodes only and keeps their place among their siblings', () => {
    expect(rowsOf(NODES, []).map((row) => row.node.key)).toEqual(['home', 'team', 'end'])
    expect(rowsOf(NODES, ['home', 'plans']).map((row) => [row.node.key, row.depth, row.position, row.count])).toEqual([
      ['home', 0, 1, 3],
      ['notes', 1, 1, 2],
      ['plans', 1, 2, 2],
      ['year', 2, 1, 1],
      ['team', 0, 2, 3],
      ['end', 0, 3, 3],
    ])
  })

  it('waits for the children of an open node that are not there yet', () => {
    expect(rowsOf(NODES, ['home', 'team']).filter((row) => row.isWaiting).map((row) => row.node.key)).toEqual(['team'])
  })
})

describe('dropping', () => {
  it('goes before, into or after the target', () => {
    expect(dropMove(NODES, 'end', PLANS, 'before')).toEqual({ key: 'end', parentKey: 'home', beforeKey: 'plans' })
    expect(dropMove(NODES, 'end', PLANS, 'inside')).toEqual({ key: 'end', parentKey: 'plans', beforeKey: null })
    expect(dropMove(NODES, 'end', NOTES, 'after')).toEqual({ key: 'end', parentKey: 'home', beforeKey: 'plans' })
  })

  it('never goes into itself or its own descendants', () => {
    expect(dropMove(NODES, 'home', HOME, 'inside')).toBeNull()
    expect(dropMove(NODES, 'home', YEAR, 'inside')).toBeNull()
    expect(dropMove(NODES, 'home', YEAR, 'before')).toBeNull()
  })

  it('says nothing when the place stays the same', () => {
    expect(dropMove(NODES, 'notes', PLANS, 'before')).toBeNull()
    expect(dropMove(NODES, 'plans', NOTES, 'after')).toBeNull()
    expect(dropMove(NODES, 'team', HOME, 'after')).toBeNull()
  })
})

describe('moving by one step', () => {
  it('goes up and down among the siblings and stops at the ends', () => {
    expect(stepMove(NODES, TEAM, 'up')).toEqual({ key: 'team', parentKey: null, beforeKey: 'home' })
    expect(stepMove(NODES, HOME, 'down')).toEqual({ key: 'home', parentKey: null, beforeKey: 'end' })
    expect(stepMove(NODES, TEAM, 'down')).toEqual({ key: 'team', parentKey: null, beforeKey: null })
    expect(stepMove(NODES, HOME, 'up')).toBeNull()
    expect(stepMove(NODES, END, 'down')).toBeNull()
  })

  it('goes into the sibling above and out behind the parent', () => {
    expect(stepMove(NODES, PLANS, 'in')).toEqual({ key: 'plans', parentKey: 'notes', beforeKey: null })
    expect(stepMove(NODES, NOTES, 'in')).toBeNull()
    expect(stepMove(NODES, YEAR, 'out')).toEqual({ key: 'year', parentKey: 'home', beforeKey: null })
    expect(stepMove(NODES, NOTES, 'out')).toEqual({ key: 'notes', parentKey: null, beforeKey: 'team' })
    expect(stepMove(NODES, HOME, 'out')).toBeNull()
  })
})

it('splits a row into a quarter before, a half inside and a quarter after', () => {
  expect([2, 14, 26].map((offset) => zoneAt(offset, 28))).toEqual(['before', 'inside', 'after'])
})
