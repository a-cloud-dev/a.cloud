import { useEffect, useState, type ReactNode } from 'react'
import { Button } from './Button'
import { later } from './timers'

const SETTLED_AFTER_MS = 700

export function SettledButton({ onClick, children }: { onClick: () => void; children: ReactNode }) {
  const [isSettled, setSettled] = useState(false)
  useEffect(() => later(() => setSettled(true), SETTLED_AFTER_MS), [])
  return (
    <Button variant="filled" disabled={!isSettled} onClick={onClick}>
      {children}
    </Button>
  )
}
