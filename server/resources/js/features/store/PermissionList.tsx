import type { ReactNode } from 'react'
import { BellIcon, type LucideIcon, PlugIcon } from 'lucide-react'
import type { StoreConnectionView, StorePermissionView, StoreSubscriptionView } from '@/types/api'
import { useT } from '@/i18n'
import { Icon } from '@/ui/Icon'
import { StatusChip } from '@/ui/kit/StatusChip'
import { permissionIcon } from './permissions'

type Props = { entries: readonly StorePermissionView[]; events?: readonly StoreSubscriptionView[]; connections?: readonly StoreConnectionView[] }

function Row({ icon, title, hint, children }: { icon: LucideIcon; title: string; hint: string; children: ReactNode }) {
  return (
    <li className="flex items-start gap-3 py-3">
      <span className="mt-0.5 text-muted-foreground">
        <Icon icon={icon} size={18} />
      </span>
      <span className="grid min-w-0 flex-1 gap-0.5">
        <span className="text-sm font-medium">{title}</span>
        <span className="text-xs text-muted-foreground">{hint}</span>
      </span>
      {children}
    </li>
  )
}

const isOn = (view: { isTurnedOff: boolean }) => !view.isTurnedOff

export function PermissionList(props: Props) {
  const t = useT()
  const entries = props.entries.filter(isOn)
  const connections = (props.connections ?? []).filter(isOn)
  const events = (props.events ?? []).filter(isOn)
  if (entries.length + connections.length + events.length === 0) return <p className="text-sm text-muted-foreground">{t('store.asksNothing')}</p>
  const added = <StatusChip label={t('store.new')} tone="warning" />
  return (
    <ul aria-label={t('store.allows')} className="m-0 list-none divide-y divide-border p-0">
      {entries.map(({ permission, title, hint, isNew }) => (
        <Row key={`${permission.capability} ${permission.resource ?? ''}`} icon={permissionIcon(permission.capability)} title={title} hint={hint}>
          {isNew ? added : null}
        </Row>
      ))}
      {connections.map(({ edge, title, hint, isNew, isChanging }) => (
        <Row key={`${edge.interface} ${edge.provider}`} icon={PlugIcon} title={title} hint={hint}>
          {isChanging ? null : <StatusChip label={t('store.onlyReads')} tone="neutral" />}
          {isNew ? added : null}
        </Row>
      ))}
      {events.map(({ subscription, title, hint, isNew, isAvailable }) => (
        <Row key={`${subscription.consumer} ${subscription.source} ${subscription.name}`} icon={BellIcon} title={title} hint={hint}>
          {isAvailable ? null : <StatusChip label={t('store.notAvailable')} tone="neutral" />}
          {isAvailable && isNew ? added : null}
        </Row>
      ))}
    </ul>
  )
}
