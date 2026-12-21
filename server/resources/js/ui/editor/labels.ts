export type EditorLabels = {
  menus: string
  quickAccess: string
  formatting: string
  selectionFormatting: string
  paletteTitle: string
  palettePlaceholder: string
  paletteEmpty: string
  paletteOpen: string
  sidePanel: string
  zoom: string
  zoomIn: string
  zoomOut: string
  pageOf: (page: number, total: number) => string
  words: (count: number) => string
  context: string
  command: (id: string, fallback: string) => string
  group: (name: string) => string
  tab: (name: string) => string
  loading: string
  more: string
  trapped: string
  recover: string
  undoShared: string
  collapseToolbar?: string
  expandToolbar?: string
  readOnly?: string
}
