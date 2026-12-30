import { useEffect, useState, type ReactNode } from 'react'
import { Button } from './Button'
import { later } from './timers'

const SETTLED_AFTER_MS = 700

export function useSettled(isOpen = true): boolean {
  const [isSettled, setSettled] = useState(false)
  useEffect(() => {
    if (!isOpen) return
    const cancel = later(() => setSettled(true), SETTLED_AFTER_MS)
    return () => {
      cancel()
      setSettled(false)
    }
  }, [isOpen])
  return isSettled
}

export function SettledButton({ onClick, children }: { onClick: () => void; children: ReactNode }) {
  const isSettled = useSettled()
  return (
    <Button variant="filled" disabled={!isSettled} onClick={onClick}>
      {children}
    </Button>
  )
}
