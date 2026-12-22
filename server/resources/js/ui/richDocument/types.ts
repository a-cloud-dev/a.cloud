export type RichSpan = {
  text: string
  bold?: boolean
  italic?: boolean
  underline?: boolean
  strike?: boolean
  code?: boolean
  link?: string | null
  color?: string | null
  background?: string | null
}

export type RichLength = { value: number; percent: boolean }

export type RichImage = {
  local?: string | null
  remote?: string | null
  alt: string
  width?: number | null
  height?: number | null
  link?: string | null
}

export type RichCell = {
  blocks: readonly RichBlock[]
  header?: boolean
  colspan?: number
  rowspan?: number
  background?: string | null
  width?: RichLength | null
  padding?: number | null
}

export type RichTable = {
  rows: readonly (readonly RichCell[])[]
  layout?: boolean
  border?: boolean
  width?: RichLength | null
  background?: string | null
}

export type RichBlock = {
  kind: 'paragraph' | 'heading' | 'item' | 'preformatted' | 'rule' | 'image' | 'table'
  level?: number
  marker?: string | null
  quote?: number
  align?: 'left' | 'center' | 'right'
  spans?: readonly RichSpan[]
  image?: RichImage | null
  table?: RichTable | null
}

export type RichImages = { count: number; shown: boolean; proxy: string }
