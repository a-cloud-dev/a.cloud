import type { DragEvent, MouseEvent, ReactNode } from 'react'
import { config, router } from '@inertiajs/react'
import type { FileEntry } from '@/types/api'
import { urls } from '@/http/url'
import { later } from '@/ui/timers'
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

let dropPending = (): void => {}

export function dropPrefetch(): void {
  dropPending()
}

export function prefetchFolder(entry: FileEntry): void {
  dropPending()
  if (!entry.isDir) return
  dropPending = later(() => router.prefetch(urls.folder(entry.id), { method: 'get' }, { cacheFor: '30s' }), config.get('prefetch.hoverDelay'))
}
