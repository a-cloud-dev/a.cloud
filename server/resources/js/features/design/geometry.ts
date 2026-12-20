import type { DesignBounds, DesignLayer, DesignPoint, DesignRender } from './model'

export function boxFrom(a: DesignPoint, b: DesignPoint): DesignBounds {
  return { x: Math.min(a.x, b.x), y: Math.min(a.y, b.y), width: Math.abs(a.x - b.x), height: Math.abs(a.y - b.y) }
}

export function paintBox(render: DesignRender | null): DesignBounds {
  if (!render) return { x: -480, y: -320, width: 960, height: 640 }
  const pad = Math.max(48, Math.max(render.width, render.height) * 0.1)
  const width = Math.max(640, render.width + 2 * pad)
  const height = Math.max(480, render.height + 2 * pad)
  return { x: render.x - (width - render.width) / 2, y: render.y - (height - render.height) / 2, width, height }
}

export function viewportBox(fit: DesignBounds, zoom: number, pan: DesignPoint): DesignBounds {
  const width = fit.width / zoom
  const height = fit.height / zoom
  return { x: fit.x + (fit.width - width) / 2 + pan.x, y: fit.y + (fit.height - height) / 2 + pan.y, width, height }
}

function ancestorsAllow(layer: DesignLayer, indexed: ReadonlyMap<string, DesignLayer>, denied: (item: DesignLayer) => boolean): boolean {
  const seen = new Set<string>()
  let current: DesignLayer | undefined = layer
  while (current && !seen.has(current.id)) {
    if (denied(current)) return false
    seen.add(current.id)
    current = current.parentId ? indexed.get(current.parentId) : undefined
  }
  return !current
}

function indexLayers(layers: readonly DesignLayer[]) {
  return new Map(layers.map((item) => [item.id, item]))
}

export function visibleLayer(layer: DesignLayer, layers: readonly DesignLayer[]): boolean {
  return ancestorsAllow(layer, indexLayers(layers), (item) => !item.visible)
}

export function layerAt(layers: readonly DesignLayer[], point: DesignPoint): DesignLayer | undefined {
  const indexed = indexLayers(layers)
  return layers.findLast((layer) => {
    const { x, y, width, height } = layer.bounds
    return width > 0 && height > 0 && layer.kind !== 'page'
      && point.x >= x && point.y >= y && point.x <= x + width && point.y <= y + height
      && ancestorsAllow(layer, indexed, (item) => !item.visible)
  })
}

export function rectEditable(layer: DesignLayer | undefined, layers: readonly DesignLayer[]): layer is DesignLayer {
  if (!layer || layer.kind.toLowerCase() !== 'rectangle') return false
  return ancestorsAllow(layer, indexLayers(layers), (item) => item.locked)
}


export function editableLayer(layer: DesignLayer | undefined, layers: readonly DesignLayer[]): layer is DesignLayer {
  return Boolean(layer && ancestorsAllow(layer, indexLayers(layers), (item) => item.locked))
}

export function boxEditable(layer: DesignLayer | undefined, layers: readonly DesignLayer[], authoring: boolean): layer is DesignLayer {
  if (!layer || (layer.kind.toLowerCase() !== 'rectangle' && !(authoring && layer.kind === 'frame'))) return false
  return editableLayer(layer, layers)
}
