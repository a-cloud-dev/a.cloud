import type { CommandDescriptor } from '@/ui/editor/engine/types'

export const SCAN_RASTER = 'ocr.scanRaster'
export const SEARCHABLE_COPY = 'ocr.searchableCopy'

type Raster = { png: string; width: number; height: number; revision: number }
export type OcrWord = { text: string; bbox: [number, number, number, number] }
type Copy = { bytes: string; words: number }
export type OcrLanguage = 'eng' | 'deu'

export function canMakeSearchableCopy(commands: readonly CommandDescriptor[], readOnly: boolean, collab: boolean) {
  return !readOnly && !collab && [SCAN_RASTER, SEARCHABLE_COPY].every((id) => commands.some((item) => item.id === id && item.enabled))
}

function integer(value: unknown): value is number {
  return typeof value === 'number' && Number.isSafeInteger(value)
}

export function asScanRaster(value: unknown): Raster | null {
  if (!value || typeof value !== 'object' ||
      !('png' in value) || typeof value.png !== 'string' || !value.png.startsWith('iVBORw0KGgo') ||
      !('width' in value) || !integer(value.width) || value.width < 1 ||
      !('height' in value) || !integer(value.height) || value.height < 1 || value.width * value.height > 12_000_000 ||
      !('revision' in value) || !integer(value.revision) || value.revision < 0) return null
  return { png: value.png, width: value.width, height: value.height, revision: value.revision }
}

export function asSearchableCopy(value: unknown): Copy | null {
  if (!value || typeof value !== 'object' ||
      !('bytes' in value) || typeof value.bytes !== 'string' || !value.bytes.startsWith('JVBERi0') ||
      !('words' in value) || !integer(value.words) || value.words < 1) return null
  return { bytes: value.bytes, words: value.words }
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
