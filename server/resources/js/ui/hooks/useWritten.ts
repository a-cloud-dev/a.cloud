import { createContext, use, useEffect, useId } from 'react'

export const WrittenHere = createContext<(key: string, isWritten: boolean) => void>(() => undefined)

export function useWritten(isWritten: boolean): void {
  const tell = use(WrittenHere)
  const key = useId()
  useEffect(() => {
    if (!isWritten) return
    tell(key, true)
    return () => tell(key, false)
  }, [isWritten, key, tell])
}
