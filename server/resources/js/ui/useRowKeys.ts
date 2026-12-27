import { useEffect, type RefObject } from 'react'

const loaded = () => import('./rowKeys').catch(() => null)

export function useRowKeys(listRef: RefObject<HTMLElement | null>): void {
  useEffect(() => {
    let stop = () => {}
    let isGone = false
    void loaded().then((keys) => {
      if (!isGone && keys && listRef.current) stop = keys.walkRows(listRef.current)
    })
    return () => {
      isGone = true
      stop()
    }
  }, [listRef])
}
