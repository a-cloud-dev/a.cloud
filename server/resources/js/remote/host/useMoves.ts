import { useSyncExternalStore } from 'react'
import type { Errors, Json } from '@a-cloud/ui/protocol'
import { useT } from '@/i18n'
import { notifyError } from '@/ui/hooks/snackbar'
import type { Session } from './session.ts'

export function useMoves(session: Session, id: number, scope: string, order: () => string) {
  const t = useT()
  const pending = useSyncExternalStore(session.moves.subscribe, () => session.moves.pending(scope))
  const refused = (errors: Errors) => {
    const reasons = Object.values(errors).join(' ')
    notifyError(`${session.plugin.name}: ${reasons || t('plugin.move.refused')}`)
  }
  const move = (detail: Json, name?: string) => session.moves.send({ name, scope, node: id, detail, order, refused })
  return [pending, move] as const
}
