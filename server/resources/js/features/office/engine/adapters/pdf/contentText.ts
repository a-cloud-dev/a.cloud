import type { CommandDescriptor } from '@/ui/editor/engine/types'

export const CONTENT_TEXT_PANEL = 'pdf:edit-source-text'
export const LIST_TEXT_LINES = 'contentText.lines'
export const REPLACE_TEXT_LINE = 'contentText.replaceLine'

export type SourceLine = { line: number; text: string; baseline: [number, number]; viewRect?: [number, number, number, number] }
export type SourceLines = { page: number; revision: number; lines: SourceLine[] }

export function canEditContentText(commands: readonly CommandDescriptor[], readOnly: boolean, collab: boolean): boolean {
  return !readOnly && !collab && [LIST_TEXT_LINES, REPLACE_TEXT_LINE].every((id) =>
    commands.some((command) => command.id === id && command.enabled),
  )
}

function printable(text: string): boolean {
  return text.length > 0 && text.length <= 160 && text.trim() === text && /^[ -~]+$/.test(text)
}

export function validReplacement(before: string, text: string): boolean {
  return text !== before && text.length === before.length && printable(text)
}

function coordinatePair(input: unknown): input is [number, number] {
  return Array.isArray(input) && input.length === 2 && input.every(Number.isFinite)
}

function sourceLine(input: unknown): input is SourceLine {
  return typeof input === 'object' && input !== null &&
    'line' in input && typeof input.line === 'number' && Number.isSafeInteger(input.line) && input.line >= 0 &&
    'text' in input && typeof input.text === 'string' && printable(input.text) &&
    'baseline' in input && coordinatePair(input.baseline)
}

export function parseSourceLines(input: unknown, page: number, revision: number): SourceLines | null {
  if (typeof input !== 'object' || input === null || !('page' in input) || input.page !== page ||
    !('revision' in input) || input.revision !== revision || !('lines' in input) ||
    !Array.isArray(input.lines) || input.lines.length > 2000 || !input.lines.every(sourceLine) ||
    new Set(input.lines.map((line) => line.line)).size !== input.lines.length) return null
  return { page, revision, lines: input.lines }
}

export function lineViewRect(line: SourceLine, width: number, height: number) {
  const box = line.viewRect
  if (!Array.isArray(box) || box.length !== 4 || !box.every(Number.isFinite)) return null
  const [x, y, w, h] = box
  return x >= 0 && y >= 0 && w > 0 && h > 0 && x + w <= width && y + h <= height ? box : null
}

export function inlineLineBox([x, y, w, h]: NonNullable<SourceLine['viewRect']>, css: number, rotation: number) {
  const turn = ((rotation % 360) + 360) % 360
  const sideways = turn === 90 || turn === 270
  const width = (sideways ? h : w) * css
  const height = (sideways ? w : h) * css
  return { left: (x + w / 2) * css - width / 2, top: (y + h / 2) * css - height / 2, width, height, turn }
}

export function replacementOf(ticket: SourceLines, line: SourceLine, text: string) {
  return { page: ticket.page, line: line.line, expectedRevision: ticket.revision, expectedText: line.text, baseline: line.baseline, text }
}
