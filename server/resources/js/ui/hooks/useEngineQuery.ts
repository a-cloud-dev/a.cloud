import { useEffect, useEffectEvent } from 'react'
import type { EngineSession } from '@/ui/editor/engine/session'

export function useEngineQuery(session: EngineSession, command: string, revision: number, done: (result: unknown) => void): void {
  const receive = useEffectEvent(done)
  useEffect(() => {
    let active = true
    const finish = (result: unknown) => {
      if (active) receive(result)
    }
    void session.query(command).then(finish, () => finish(null))
    return () => { active = false }
  }, [session, command, revision])
}
