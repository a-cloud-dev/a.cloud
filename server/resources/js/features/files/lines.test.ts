import { describe, expect, it } from 'vitest'
import { entriesInBox, lineOfEntry, rowLines, tileColumns, tileLines } from './lines'

const IDS = Array.from({ length: 10 }, (_, index) => 100 + index)

describe('lines of the file list', () => {
  it('a list has one line for each entry', () => {
    expect(rowLines(IDS)).toHaveLength(10)
    expect(lineOfEntry(rowLines(IDS), 7)).toBe(7)
  })

  it('tiles have a heading for folders and for files and as many tiles in a line as fit', () => {
    const lines = tileLines(IDS, 3, 4)
    expect(lines.map((line) => line.section ?? line.count)).toEqual(['folders', 3, 'files', 4, 3])
    expect(lineOfEntry(lines, 8)).toBe(4)
    expect([tileColumns(300), tileColumns(700), tileColumns(1400)]).toEqual([1, 3, 6])
  })

  it('a box reaches every entry of the lines it covers, drawn or not', () => {
    const rows = entriesInBox(rowLines(IDS), [2, 3, 4], { left: 0, top: 0, right: 5, bottom: 5 }, 1, 800)
    expect(rows).toEqual([2, 3, 4])
    const tiles = entriesInBox(tileLines(IDS, 0, 4), [1, 2], { left: 220, top: 0, right: 500, bottom: 5 }, 4, 836)
    expect(tiles).toEqual([1, 2, 5, 6])
  })
})
