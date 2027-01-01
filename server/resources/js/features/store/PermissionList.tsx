import type { ReactNode } from 'react'
import { BellIcon, type LucideIcon, PlugIcon } from 'lucide-react'
import type { StoreConnectionView, StorePermissionView, StoreSubscriptionView, WithdrawnThing } from '@/types/api'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Icon } from '@/ui/Icon'
import { StatusChip } from '@/ui/kit/StatusChip'
import { permissionIcon } from './permissions'

type Withdraw = (title: string, thing: WithdrawnThing) => void

export type PermissionListProps = { entries: readonly StorePermissionView[]; events?: readonly StoreSubscriptionView[]; connections?: readonly StoreConnectionView[]; onWithdraw?: Withdraw }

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

export function PermissionList(props: PermissionListProps) {
  const t = useT()
  const entries = props.entries.filter(isOn)
  const connections = (props.connections ?? []).filter(isOn)
  const events = (props.events ?? []).filter(isOn)
  if (entries.length + connections.length + events.length === 0) {
    const asked = props.entries.length + (props.connections?.length ?? 0) + (props.events?.length ?? 0)
    return <p className="text-sm text-muted-foreground">{t(asked === 0 ? 'store.asksNothing' : 'store.allTurnedOff')}</p>
  }
  const added = <StatusChip label={t('store.new')} tone="warning" />
  const { onWithdraw } = props
  const withdraw = (title: string, thing: WithdrawnThing) =>
    onWithdraw ? (
      <Button compact variant="outlined" aria-label={t('store.managed.withdrawNamed', { what: title })} onClick={() => onWithdraw(title, thing)}>
        {t('store.managed.withdraw')}
      </Button>
    ) : null
  return (
    <ul aria-label={t('store.allows')} className="m-0 list-none divide-y divide-border p-0">
      {entries.map(({ permission, title, hint, isNew }) => (
        <Row key={`${permission.capability} ${permission.resource ?? ''}`} icon={permissionIcon(permission.capability)} title={title} hint={hint}>
          {isNew ? added : null}
          {withdraw(title, { kind: 'permission', ...permission })}
        </Row>
      ))}
      {connections.map(({ edge, title, hint, isNew, isChanging }) => (
        <Row key={`${edge.interface} ${edge.provider}`} icon={PlugIcon} title={title} hint={hint}>
          {isChanging ? null : <StatusChip label={t('store.onlyReads')} tone="neutral" />}
          {isNew ? added : null}
          {withdraw(title, { kind: 'connection', consumerDigest: edge.consumerDigest, interface: edge.interface, provider: edge.provider, providerDigest: edge.providerDigest })}
        </Row>
      ))}
      {events.map(({ subscription, title, hint, isNew, isAvailable }) => (
        <Row key={`${subscription.consumer} ${subscription.source} ${subscription.name}`} icon={BellIcon} title={title} hint={hint}>
          {isAvailable ? null : <StatusChip label={t('store.notAvailable')} tone="neutral" />}
          {isAvailable && isNew ? added : null}
          {withdraw(title, { kind: 'event', consumerDigest: subscription.consumerDigest, source: subscription.source, name: subscription.name })}
        </Row>
      ))}
    </ul>
  )
}
