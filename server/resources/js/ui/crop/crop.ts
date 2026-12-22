export type CropView = { width: number; height: number; frame: number; zoom: number; x: number; y: number }

export function coverScale(width: number, height: number, frame: number): number {
  return frame / Math.min(width, height)
}

export function clampOffset(view: CropView): { x: number; y: number } {
  const scale = coverScale(view.width, view.height, view.frame) * view.zoom
  const limitX = Math.max(0, (view.width * scale - view.frame) / 2)
  const limitY = Math.max(0, (view.height * scale - view.frame) / 2)
  return { x: Math.min(limitX, Math.max(-limitX, view.x)), y: Math.min(limitY, Math.max(-limitY, view.y)) }
}

export function cropSource(view: CropView): { sx: number; sy: number; size: number } {
  const scale = coverScale(view.width, view.height, view.frame) * view.zoom
  const { x, y } = clampOffset(view)
  const size = view.frame / scale
  return { sx: view.width / 2 - size / 2 - x / scale, sy: view.height / 2 - size / 2 - y / scale, size }
}

export const MAX_ZOOM = 4
