import type { CommandDescriptor } from '@/ui/editor/engine/types'

export const SCAN_PLAN = 'ocr.scanPlan'
export const SCAN_RASTER = 'ocr.scanRaster'
export const SEARCHABLE_COPY = 'ocr.searchableCopy'

type Raster = { page: number; png: string; width: number; height: number; revision: number }
export type OcrWord = { text: string; bbox: [number, number, number, number] }
type Copy = { bytes: string; words: number; pages: number }
export type ScanPage = { page: number; width: number; height: number; words: OcrWord[] }
export type OcrLanguage = 'eng' | 'deu'

export function canMakeSearchableCopy(commands: readonly CommandDescriptor[], readOnly: boolean, collab: boolean) {
  return !readOnly && !collab && [SCAN_PLAN, SCAN_RASTER, SEARCHABLE_COPY].every((id) => commands.some((item) => item.id === id && item.enabled))
}

function integer(value: unknown): value is number {
  return typeof value === 'number' && Number.isSafeInteger(value)
}

export function asScanPlan(value: unknown): { pages: number[]; revision: number } | null {
  if (!value || typeof value !== 'object' ||
      !('pages' in value) || !Array.isArray(value.pages) || value.pages.length < 1 || value.pages.length > 12 ||
      !value.pages.every((page): page is number => integer(page) && page >= 0 && page < 24) ||
      new Set(value.pages).size !== value.pages.length ||
      !('revision' in value) || !integer(value.revision) || value.revision < 0) return null
  return { pages: value.pages, revision: value.revision }
}

export function asScanRaster(value: unknown): Raster | null {
  if (!value || typeof value !== 'object' ||
      !('page' in value) || !integer(value.page) || value.page < 0 || value.page >= 24 ||
      !('png' in value) || typeof value.png !== 'string' || !value.png.startsWith('iVBORw0KGgo') ||
      !('width' in value) || !integer(value.width) || value.width < 1 ||
      !('height' in value) || !integer(value.height) || value.height < 1 || value.width * value.height > 12_000_000 ||
      !('revision' in value) || !integer(value.revision) || value.revision < 0) return null
  return { page: value.page, png: value.png, width: value.width, height: value.height, revision: value.revision }
}

export function asSearchableCopy(value: unknown): Copy | null {
  if (!value || typeof value !== 'object' ||
      !('bytes' in value) || typeof value.bytes !== 'string' || !value.bytes.startsWith('JVBERi0') ||
      !('words' in value) || !integer(value.words) || value.words < 1 ||
      !('pages' in value) || !integer(value.pages) || value.pages < 1 || value.pages > 12) return null
  return { bytes: value.bytes, words: value.words, pages: value.pages }
}

export function searchableName(fileName?: string) {
  const clean = fileName?.trim().replace(/\.pdf$/i, '')
  return `${clean || 'document'}-searchable.pdf`
}

export function makeWord(text: string, bbox: OcrWord['bbox'], width: number, height: number): OcrWord | null {
  const clean = text.trim().normalize('NFC')
  const [x0, y0, x1, y1] = bbox
  if (!clean || clean.length > 64 || /[\s\p{Cc}]/u.test(clean) || !bbox.every(integer) || x0 < 0 || y0 < 0 || x1 > width || y1 > height || x1 <= x0 || y1 <= y0) return null
  return { text: clean, bbox }
}
