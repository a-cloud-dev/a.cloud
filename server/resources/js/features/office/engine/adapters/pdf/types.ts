export type CropInsets = { left: number; bottom: number; right: number; top: number }

export type PdfPage = { w: number; h: number; number: number; rotation: number; label: string; mediaW?: number; mediaH?: number; cropInsets?: CropInsets }

export type Box = { page: number; x: number; y: number; w: number; h: number }

export type MatchBox = Box & { current: boolean }

export type FieldKind = 'text' | 'checkbox' | 'radio' | 'button' | 'combo' | 'list' | 'signature'

export type FieldWidget = Box & { on: string | null }

export type PdfField = {
  name: string
  kind: FieldKind
  value: string[]
  options: [string, string][]
  multiline: boolean
  readOnly: boolean
  maxLen: number | null
  tooltip: string | null
  widgets: FieldWidget[]
}

export type PdfAnnotation = Box & { id: string | null; index: number; subtype: string; author: string | null; contents: string | null }

export type PdfView = {
  revision: number
  pages: PdfPage[]
  selection: Box[]
  matches: MatchBox[]
  matchCount: number
  matchIndex: number
  matchPage: number | null
  selectedText: string
  selectedPages: number[]
  fields: PdfField[]
  annotations: PdfAnnotation[]
  redactionMarks: number
}

export type Point = { page: number; x: number; y: number }

export type ToolId = 'note' | 'freetext' | 'ink' | 'rectangle' | 'oval' | 'line' | 'redact'

export const TOOL_PREFIX = 'tool:'

export function toolOf(panel: string | null | undefined): ToolId | null {
  if (!panel?.startsWith(TOOL_PREFIX)) return null
  const id = panel.slice(TOOL_PREFIX.length)
  return id === 'note' || id === 'freetext' || id === 'ink' || id === 'rectangle' || id === 'oval' || id === 'line' || id === 'redact' ? id : null
}

export const EMPTY_PDF: PdfView = { revision: 0, pages: [], selection: [], matches: [], matchCount: 0, matchIndex: 0, matchPage: null, selectedText: '', selectedPages: [0], fields: [], annotations: [], redactionMarks: 0 }
