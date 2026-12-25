import { useSyncExternalStore } from 'react'
import { useOpenedInPlace } from '@/ui/hooks/useOpenedInPlace'
import type { Session } from './session.ts'

export function useInPlace(session: Session, open: boolean): boolean {
  const tree = useSyncExternalStore(session.subscribe, () => session.state().tree)
  return useOpenedInPlace(open, tree, !session.state().standing)
}
