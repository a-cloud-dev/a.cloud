import type { DragEvent, MouseEvent, ReactNode } from 'react'
import { router } from '@inertiajs/react'
import type { FileEntry } from '@/types/api'
import { urls } from '@/http/url'
import type { MenuEntry } from '@/ui/Menu'

export type EntryBinding = {
  onNameClick: (event: MouseEvent) => void
  onToggle: () => void
  onClick: (event: MouseEvent) => void
  onDoubleClick: () => void
  onContextMenu: () => void
  onDragStart: (event: DragEvent) => void
  onDragEnd: () => void
  onDropEntries: (ids: readonly number[]) => void
  onDropFiles: (transfer: DataTransfer) => void
  menu: () => MenuEntry[]
  draggable: boolean
  canDrop: boolean
  editor: ReactNode
}

export function prefetchFolder(entry: FileEntry): void {
  if (entry.isDir) router.prefetch(urls.folder(entry.id), { method: 'get' }, { cacheFor: '30s' })
}
