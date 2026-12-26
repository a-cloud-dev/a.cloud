import type { Rect } from './marquee'

export type Line = { key: string | number; section: 'folders' | 'files' | null; from: number; count: number }

export const TILE_GAP = 12
export const GRID_PADDING = 16

const ROW_HEIGHT = 36
const HEADING_HEIGHT = 32
const FOLDER_LINE = 50
const FILE_LINE_EXTRA = 58
const THUMBNAIL_RATIO = 3 / 4
const COLUMN_STEPS = [
  [1280, 6],
  [1152, 5],
  [896, 4],
  [672, 3],
  [448, 2],
] as const

export function tileColumns(width: number): number {
  return COLUMN_STEPS.find(([least]) => width >= least)?.[1] ?? 1
}

export function rowLines(ids: readonly number[]): Line[] {
  return ids.map((id, from) => ({ key: id, section: null, from, count: 1 }))
}

function section(name: 'folders' | 'files', ids: readonly number[], from: number, to: number, columns: number): Line[] {
  if (to <= from) return []
  const tiles = Array.from({ length: Math.ceil((to - from) / columns) }, (_, at) => {
    const start = from + at * columns
    return { key: ids[start] ?? start, section: null, from: start, count: Math.min(columns, to - start) }
  })
  return [{ key: name, section: name, from, count: 0 }, ...tiles]
}

export function tileLines(ids: readonly number[], folders: number, columns: number): Line[] {
  return [...section('folders', ids, 0, folders, columns), ...section('files', ids, folders, ids.length, columns)]
}

export function lineOfEntry(lines: readonly Line[], entry: number): number {
  return lines.findIndex((line) => entry >= line.from && entry < line.from + line.count)
}

export function lineHeight(line: Line | undefined, folders: number, width: number, isGrid: boolean): number {
  if (!isGrid) return ROW_HEIGHT
  if (!line || line.section) return HEADING_HEIGHT
  if (line.from < folders) return FOLDER_LINE
  const columns = tileColumns(width)
  const tile = (width - (columns - 1) * TILE_GAP) / columns
  return Math.round(Math.max(0, tile - 16) * THUMBNAIL_RATIO) + FILE_LINE_EXTRA
}

export function entriesInBox(lines: readonly Line[], picked: readonly number[], box: Rect, columns: number, width: number): number[] {
  const tile = (width - (columns - 1) * TILE_GAP) / columns
  const touches = (column: number) => {
    const left = GRID_PADDING + column * (tile + TILE_GAP)
    return box.left < left + tile && box.right > left
  }
  return picked.flatMap((at) => {
    const line = lines[at]
    if (!line) return []
    const entries = Array.from({ length: line.count }, (_, column) => ({ column, entry: line.from + column }))
    return entries.filter(({ column }) => columns === 1 || touches(column)).map(({ entry }) => entry)
  })
}
