import { useState } from 'react'
import { useTree } from './part.ts'
import type { Session } from './session.ts'

export function useInPlace(session: Session, open: boolean): boolean {
  const tree = useTree(session)
  const [closed, setClosed] = useState<{ tree: object; address: string } | null>(null)
  if (!open && !session.state().standing && closed?.tree !== tree) setClosed({ tree, address: location.href })
  return open && closed?.address === location.href
}
