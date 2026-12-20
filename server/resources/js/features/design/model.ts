export type DesignBounds = { x: number; y: number; width: number; height: number }
export type DesignLayer = DesignBounds & {
  id: string
  parentId: string | null
  kind: string
  name: string
  visible: boolean
  locked: boolean
  rotation: number
  fill?: string | null
  text?: { characters: string | null; fontFamily: string; fontSize: number }
  bounds: DesignBounds
}
export type DesignSnapshot = {
  name: string
  pageId: string
  pages: readonly { id: string; name: string }[]
  layers: readonly DesignLayer[]
  issues: readonly string[]
  createdId?: string
  canUndo?: boolean
  canRedo?: boolean
  sourceFormat?: 'fig' | 'figcraft'
}
export type DesignRender = DesignBounds & { url: string }
export type RectangleProperties = Partial<DesignBounds & { name: string; fill: string; rotation: number }>
export type TextProperties = Partial<DesignPoint & { name: string; fill: string; rotation: number; fontFamily: string; fontSize: number; characters: string }>
export type DesignAction =
  | { op: 'rectangle.create' | 'frame.create'; args: RectangleProperties & { parentId?: string } }
  | { op: 'text.create'; args: TextProperties & { characters: string; parentId?: string } }
  | { op: 'text.update'; args: TextProperties & { id: string } }
  | { op: 'rectangle.update' | 'frame.update'; args: RectangleProperties & { id: string } }
  | { op: 'layer.update'; args: { id: string; name?: string; visible?: boolean; locked?: boolean } }
  | { op: 'page.select'; args: { id: string } }
  | { op: 'undo' | 'redo' }
export type DesignTool = 'select' | 'rectangle' | 'frame' | 'text' | 'pan'
export type DesignPoint = { x: number; y: number }
export type RunDesignAction = (action: DesignAction) => Promise<DesignSnapshot | void>
