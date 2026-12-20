import { useT } from '@/i18n'
import type { CollabParticipant } from '@/types/api'
import { PresenceStack } from '@/ui/PresenceStack'
import { CollabStatusChip, ResetDialog, RevokedState, ViewOnlyBanner, type CollabLabels, type CollabStatusKind } from '@/ui/editor/collab/CollabStates'

export function useCollabLabels(): CollabLabels {
  const t = useT()
  return {
    live: t('collab.status.live'),
    connecting: t('collab.status.connecting'),
    offline: t('collab.status.offline'),
    view: t('collab.status.view'),
    retry: t('collab.status.retry'),
    viewBanner: t('collab.view.banner'),
    viewCopy: t('collab.view.copy'),
    revokedTitle: t('collab.revoked.title'),
    revokedBody: t('collab.revoked.body'),
    revokedBack: t('collab.revoked.back'),
    resetTitle: t('office.conflict.title'),
    resetBody: t('office.conflict.body'),
    resetKeep: t('office.conflict.keep'),
    resetReload: t('office.conflict.reload'),
    resetCopy: t('office.conflict.copy'),
  }
}

export function CollabPresence({ participants, youConnection, compact }: { participants: readonly CollabParticipant[]; youConnection: string | null; compact?: boolean }) {
  const t = useT()
  const labels = {
    group: t('collab.present.label'),
    you: t('collab.present.you'),
    viewing: t('collab.present.viewing'),
    editing: t('collab.present.editing'),
    none: t('collab.present.none'),
  }
  return <PresenceStack participants={participants} youConnection={youConnection} labels={labels} compact={compact} />
}

type Props = {
  status: CollabStatusKind
  pending: number
  busy: boolean
  onRetry: () => void
  onCopy: () => void
  onReload: () => void
  onKeep: () => void
  onBack: () => void
}

export function CollabChrome({ status, pending, busy, onRetry, onCopy, onReload, onKeep, onBack }: Props) {
  const labels = useCollabLabels()
  if (status === 'revoked') return <RevokedState labels={labels} onBack={onBack} />
  return (
    <>
      <CollabStatusChip status={status} pending={pending} labels={labels} onRetry={onRetry} />
      {status === 'view' ? <ViewOnlyBanner labels={labels} onCopy={onCopy} busy={busy} /> : null}
      <ResetDialog open={status === 'reset'} hasChanges={pending > 0} busy={busy} labels={labels} onCopy={onCopy} onReload={onReload} onKeep={onKeep} />
    </>
  )
}
