import { createContext, use, type DragEvent, type KeyboardEvent, type ReactNode } from 'react'

export type ListRow = {
  props: {
    'data-item': string
    'data-checked'?: true
    draggable?: boolean
    tabIndex?: number
    onDragStart?: (event: DragEvent<HTMLElement>) => void
    onDragEnd?: () => void
    onDragOver?: (event: DragEvent<HTMLElement>) => void
    onDrop?: (event: DragEvent<HTMLElement>) => void
    onKeyDown?: (event: KeyboardEvent<HTMLElement>) => void
  }
  className?: string
  check?: ReactNode
  menu?: ReactNode
}

export type ListRows = (item: string, title: string, pressable: boolean) => ListRow

export const ListRowsContext = createContext<ListRows | null>(null)

export function useListRow(item: string | undefined, title: string, pressable: boolean): ListRow | null {
  const rows = use(ListRowsContext)
  return rows && item !== undefined ? rows(item, title, pressable) : null
}
