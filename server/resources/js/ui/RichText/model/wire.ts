export type JsonValue = string | number | boolean | null | JsonValue[] | { [key: string]: JsonValue }

export type DocMark = { type: string; attrs?: { [key: string]: JsonValue } }

export type DocNode = { type: string; attrs?: { [key: string]: JsonValue }; content?: DocNode[]; marks?: DocMark[]; text?: string }

export type Align = 'left' | 'center' | 'right' | 'justify'

export type Indent = { left?: number; right?: number; firstLine?: number; hanging?: number }

export type Spacing = { before?: number; after?: number; line?: number; lineRule?: 'auto' | 'exact' | 'atLeast' }

export type ListAttrs = { numId: number | null; level: number; kind: 'bullet' | 'ordered'; format: string; text: string }

export type RunFormat = { bold?: boolean; italic?: boolean; underline?: boolean; strike?: boolean; color?: string; fontFamily?: string; fontSize?: number }

export type DocStyle = {
  id: string
  name: string
  kind: 'paragraph' | 'character' | 'table'
  basedOn: string | null
  paragraph: { align?: Align | null; indent?: Indent | null; spacing?: Spacing | null }
  run: RunFormat
}

export type DocDefaults = { fontFamily: string; fontSize: number; paragraph: { spacing?: Spacing | null } }

export type PageSetup = { width: number; height: number; margin: { top: number; right: number; bottom: number; left: number }; landscape: boolean }

export type HeaderFooter = { id: string; kind: 'header' | 'footer'; variant: 'default' | 'first' | 'even'; doc: DocNode }

export type DocComment = { id: string; author: string; date: string | null; doc: DocNode; parent?: string; resolved: boolean; paraId?: string }

export type MediaRef = { part: string; mime: string; size: number }

export type DocumentModel = {
  kind: 'document'
  doc: DocNode
  styles: DocStyle[]
  defaults: DocDefaults
  page: PageSetup
  headers: HeaderFooter[]
  comments: DocComment[]
  media: MediaRef[]
}
