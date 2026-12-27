import { useEffect, type RefObject } from 'react'
import { walkRows } from './rowKeys'

export function useRowKeys(listRef: RefObject<HTMLElement | null>): void {
  useEffect(() => (listRef.current ? walkRows(listRef.current) : undefined), [listRef])
}
