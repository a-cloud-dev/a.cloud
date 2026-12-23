import { useSyncExternalStore } from 'react'
import { useArrivals } from '@/ui/hooks/useLeaveGuard'
import { anyKept, forget, subscribeKept } from './kept.ts'
import { LeaveGuard } from './leaving.tsx'

const signsOut = (url: URL): boolean => url.pathname === '/logout'

export function KeptGuard() {
  const held = useSyncExternalStore(subscribeKept, anyKept, () => false)
  useArrivals((person) => forget((owner) => person !== undefined && person !== owner))
  return held ? <LeaveGuard asks={signsOut} onDiscard={() => forget()} /> : null
}
