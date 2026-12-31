import { useState } from 'react'
import { router } from '@inertiajs/react'
import type { AppManagementView, ManagementStopView, ManagementView, StoreTurnedOff } from '@/types/api'
import { useFormat, useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { ConfirmDialog } from '@/ui/ConfirmDialog'
import { managedPath } from './managed'
import { EmergencyDialog } from './onPress'

type App = { id: string; name: string; turnedOff: readonly StoreTurnedOff[] }

const named = (what: string, entries: readonly StoreTurnedOff[]): string => entries.find(({ refusal }) => [refusal.subject, refusal.object, `${refusal.subject} ${refusal.object}`].includes(what))?.name ?? what

function Stopped({ app, stop, isManaged }: { app: App; stop: ManagementStopView; isManaged: boolean }) {
  const t = useT()
  const format = useFormat()
  const [asking, setAsking] = useState(false)
  const said = { app: app.name, what: named(stop.what, app.turnedOff), by: stop.by ?? t('store.managed.anAdministrator'), day: format.date(stop.at), why: stop.why }
  const back = () => router.delete(managedPath(app.id, 'emergency'), { preserveScroll: true, onFinish: () => setAsking(false) })
  return (
    <Callout tone="warning" title={t(stop.isWholeApp ? 'store.managed.stoppedTitle' : 'store.managed.withdrawnTitle')}>
      <p>{t(stop.isWholeApp ? 'store.managed.stoppedBody' : 'store.managed.withdrawnBody', said)}</p>
      <Button variant="outlined" onClick={() => setAsking(true)}>
        {t('store.managed.handBack')}
      </Button>
      {asking ? <ConfirmDialog title={t('store.managed.handBackTitle', { app: app.name })} description={t(isManaged ? 'store.managed.handBackBody' : 'store.managed.handBackFree')} confirmLabel={t('store.managed.handBack')} danger={false} onConfirm={back} onCancel={() => setAsking(false)} /> : null}
    </Callout>
  )
}

function Managed({ app, managed, isStopped }: { app: App; managed: ManagementView; isStopped: boolean }) {
  const t = useT()
  const format = useFormat()
  const [asking, setAsking] = useState<'stop' | 'end' | null>(null)
  const close = () => setAsking(null)
  const end = () => router.delete(managedPath(app.id, 'management'), { preserveScroll: true, onFinish: close })
  return (
    <Callout title={t('store.managed.by', { manager: managed.manager })}>
      <p>{t('store.managed.byBody')}</p>
      {managed.lastSeenAt === null ? null : <p>{t('store.managed.lastSeen', { day: format.date(managed.lastSeenAt) })}</p>}
      {managed.hasKey ? null : <p>{t('store.managed.noKey')}</p>}
      <div className="flex flex-wrap gap-2">
        {isStopped ? null : (
          <Button variant="outlined" onClick={() => setAsking('stop')}>
            {t('store.managed.stopNow')}
          </Button>
        )}
        <Button variant="outlined" onClick={() => setAsking('end')}>
          {t('store.managed.end')}
        </Button>
      </div>
      {asking === 'stop' ? <EmergencyDialog id={app.id} title={t('store.managed.stopTitle', { app: app.name })} thing={{ kind: 'app' }} submit={t('store.managed.stopNow')} onClose={close} /> : null}
      {asking === 'end' ? <ConfirmDialog title={t('store.managed.endTitle', { app: app.name })} description={t('store.managed.endBody')} confirmLabel={t('store.managed.end')} onConfirm={end} onCancel={close} /> : null}
    </Callout>
  )
}

export function ManagedApp({ app, management }: { app: App; management: AppManagementView }) {
  const t = useT()
  const { managed, stop, ended } = management
  const allow = (manager: string) => router.put(managedPath(app.id, 'management'), { manager }, { preserveScroll: true })
  return (
    <>
      {managed ? <Managed app={app} managed={managed} isStopped={stop?.isWholeApp ?? false} /> : null}
      {stop ? <Stopped app={app} stop={stop} isManaged={managed !== null} /> : null}
      {ended.map((manager) => (
        <Callout key={manager}>
          <p>{t('store.managed.ended', { manager })}</p>
          <Button variant="outlined" onClick={() => allow(manager)}>
            {t('store.managed.allowAgain')}
          </Button>
        </Callout>
      ))}
    </>
  )
}
