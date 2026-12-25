import { useOpenedInPlace } from '@/ui/hooks/useOpenedInPlace'
import { useTree } from './part.ts'
import type { Session } from './session.ts'

export function useInPlace(session: Session, open: boolean): boolean {
  const tree = useTree(session)
  return useOpenedInPlace(open, tree, !session.state().standing)
}
