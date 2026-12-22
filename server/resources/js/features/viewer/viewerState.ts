export type ViewerItem = { id: number; name: string; mime: string; size: number }
export type ViewerKind = 'image' | 'pdf' | 'video' | 'audio' | 'markdown' | 'text' | 'none'

export function viewerKind(item: Pick<ViewerItem, 'mime' | 'name'>): ViewerKind {
  const { mime, name } = item
  if (mime === 'text/markdown' || /\.(md|markdown)$/i.test(name)) return 'markdown'
  if (mime.startsWith('image/')) return 'image'
  if (mime === 'application/pdf') return 'pdf'
  if (mime.startsWith('video/')) return 'video'
  if (mime.startsWith('audio/')) return 'audio'
  if (mime.startsWith('text/') || mime === 'application/json' || mime === 'application/xml' || /\.(tex|ltx|bib)$/i.test(name)) return 'text'
  return 'none'
}

export function stepTo(items: readonly ViewerItem[], currentId: number, delta: 1 | -1): number | null {
  const index = items.findIndex((item) => item.id === currentId)
  if (index < 0) return null
  const next = items[index + delta]
  return next ? next.id : null
}

export type ViewerKey = 'ArrowLeft' | 'ArrowRight' | 'Home' | 'End'

export function targetFor(items: readonly ViewerItem[], currentId: number, key: string): number | null {
  switch (key) {
    case 'ArrowLeft':
      return stepTo(items, currentId, -1)
    case 'ArrowRight':
      return stepTo(items, currentId, 1)
    case 'Home':
      return items[0]?.id ?? null
    case 'End':
      return items[items.length - 1]?.id ?? null
    default:
      return null
  }
}
