import { useState } from 'react'
import type { WithdrawnThing } from '@/types/api'
import { useT } from '@/i18n'
import { EmergencyDialog } from './EmergencyDialog'
import { PermissionList, type PermissionListProps } from './PermissionList'

type Asked = { title: string; thing: WithdrawnThing }

export function ManagedPermissions({ id, app, ...list }: { id: string; app: string } & Omit<PermissionListProps, 'onWithdraw'>) {
  const t = useT()
  const [asked, setAsked] = useState<Asked | null>(null)
  return (
    <>
      <PermissionList {...list} onWithdraw={(title, thing) => setAsked({ title, thing })} />
      {asked ? <EmergencyDialog id={id} title={t('store.managed.withdrawTitle', { app, what: asked.title })} thing={asked.thing} submit={t('store.managed.withdraw')} onClose={() => setAsked(null)} /> : null}
    </>
  )
}
