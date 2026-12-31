import { router } from '@inertiajs/react'
import { useState } from 'react'
import type { AdminAppView, AppWithdrawalView } from '@/types/api'
import { useT } from '@/i18n'
import { Callout } from '@/ui/Callout'
import { ConfirmDialog } from '@/ui/ConfirmDialog'
import { Switch } from '@/ui/Fields'

function useReason(withdrawn: AppWithdrawalView) {
  const t = useT()
  return withdrawn.reason === null ? t('store.withdrawn.noReason') : t('store.withdrawn.reason', { reason: withdrawn.reason })
}

function OnDespite({ name, withdrawn, onConfirm, onClose }: { name: string; withdrawn: AppWithdrawalView; onConfirm: () => void; onClose: () => void }) {
  const t = useT()
  const reason = useReason(withdrawn)
  return <ConfirmDialog title={t('store.withdrawn.ask', { name })} description={`${reason} ${t('store.withdrawn.askBody')}`} confirmLabel={t('store.withdrawn.confirm')} onConfirm={onConfirm} onCancel={onClose} />
}

export function OnSwitch({ app }: { app: AdminAppView }) {
  const t = useT()
  const [isAsking, setAsking] = useState(false)
  const { card, withdrawn } = app
  const mustAsk = withdrawn !== null && withdrawn.isStopped && !withdrawn.isOverruled
  const turn = (enabled: boolean, despiteWithdrawal?: string) => router.put(`/admin/apps/${encodeURIComponent(card.id)}/enabled`, { enabled, despiteWithdrawal }, { preserveScroll: true })
  const confirm = () => {
    setAsking(false)
    turn(true, withdrawn?.version)
  }
  return (
    <>
      <Switch label={t('store.enabled', { name: card.name })} checked={app.isEnabled} onChange={(enabled) => (enabled && mustAsk ? setAsking(true) : turn(enabled))} />
      {isAsking && withdrawn ? <OnDespite name={card.name} withdrawn={withdrawn} onConfirm={confirm} onClose={() => setAsking(false)} /> : null}
    </>
  )
}

function Told({ withdrawn, isOn }: { withdrawn: AppWithdrawalView; isOn: boolean }) {
  const t = useT()
  const reason = useReason(withdrawn)
  const hint = withdrawn.isStopped ? (isOn ? 'store.withdrawn.overruled' : 'store.withdrawn.stopped') : 'store.withdrawn.warned'
  return (
    <Callout tone={withdrawn.isStopped ? 'danger' : 'warning'} title={t('store.withdrawn.title', { version: withdrawn.version })}>
      <p className="m-0">{reason}</p>
      <p className="m-0">{t(hint)}</p>
    </Callout>
  )
}

export function Withdrawn({ app }: { app: AdminAppView }) {
  return app.withdrawn ? <Told withdrawn={app.withdrawn} isOn={app.isEnabled} /> : null
}
