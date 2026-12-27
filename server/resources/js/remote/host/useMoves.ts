import { useSyncExternalStore } from 'react'
import type { Errors, Json } from '@a-cloud/ui/protocol'
import { useT } from '@/i18n'
import { notifyError } from '@/ui/dom/snackbar'
import type { Session } from './session.ts'

const questions = (session: Session) => [...session.state().tree.nodes.values()].filter((node) => node.type === 'Dialog' && node.props.open).length

export function useMoves(session: Session, id: number, scope: string, order: () => string) {
  const t = useT()
  const pending = useSyncExternalStore(session.moves.subscribe, () => session.moves.pending(scope))
  const refused = (errors: Errors) => {
    const reasons = Object.values(errors).join(' ')
    notifyError(`${session.plugin.name}: ${reasons || t('plugin.move.refused')}`)
  }
  const move = (detail: Json, name?: string) => session.moves.send({ name, scope, node: id, detail, order: () => `${questions(session)} ${order()}`, refused })
  return [pending, move] as const
}
