import type { ComponentApprovalView, ComponentEngineView, ComponentGrantView } from '@/types/api'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Card } from '@/ui/Card'
import type { Ask } from './confirm'
import { capabilityMessage, unknownPermission } from './engine'
import type { EngineActions } from './useEngineActions'

type Props = { engine: ComponentEngineView; names: ReadonlyMap<string, string>; actions: EngineActions; ask: Ask }

function Row({ title, detail, disabled, onRevoke }: { title: string; detail: string | null; disabled: boolean; onRevoke: () => void }) {
  const t = useT()
  return (
    <li className="flex flex-wrap items-center justify-between gap-2 py-2">
      <div className="min-w-0">
        <p className="text-sm">{title}</p>
        {detail === null ? null : <p className="break-all font-mono text-xs text-muted-foreground">{detail}</p>}
      </div>
      <Button variant="outlined" compact disabled={disabled} aria-label={t('admin.engine.revokeNamed', { what: detail === null ? title : `${title}, ${detail}` })} onClick={onRevoke}>
        {t('admin.engine.revoke')}
      </Button>
    </li>
  )
}

export function EngineAccess({ engine, names, actions, ask }: Props) {
  const t = useT()
  const nameOf = (plugin: string) => names.get(plugin) ?? plugin
  const versionOf = (digest: string) => engine.versions.find((version) => version.digest === digest)?.version ?? ''
  const used = (approval: ComponentApprovalView) =>
    t('admin.engine.review.uses', {
      consumer: `${nameOf(approval.consumer)} ${versionOf(approval.consumerDigest)}`.trim(),
      provider: nameOf(approval.provider),
      version: versionOf(approval.providerDigest),
    }).trim()
  const confirmLabel = t('admin.engine.revoke')

  const revokeGrant = (grant: ComponentGrantView) =>
    ask({
      title: t('admin.engine.access.revokeGrantTitle'),
      description: t('admin.engine.access.revokeGrantBody', { plugin: nameOf(grant.plugin) }),
      confirmLabel,
      run: () => actions.run('put', '/admin/plugins/components/grants', { plugin: grant.plugin, capability: grant.capability, resource: grant.resource, granted: false }),
    })

  const revokeApproval = (approval: ComponentApprovalView) =>
    ask({
      title: t('admin.engine.access.revokeApprovalTitle'),
      description: t('admin.engine.access.revokeApprovalBody', { consumer: nameOf(approval.consumer), provider: nameOf(approval.provider) }),
      confirmLabel,
      run: () => actions.run('put', '/admin/plugins/components/approvals', { ...approval, approved: false }),
    })

  return (
    <Card title={t('admin.engine.access.title')}>
      {engine.grants.length + engine.approvals.length === 0 ? <p className="text-sm text-muted-foreground">{t('admin.engine.access.none')}</p> : null}
      <ul className="divide-y divide-border">
        {engine.grants.map((grant) => {
          const meaning = t(capabilityMessage(grant.capability), { resource: grant.resource ?? '' })
          return (
            <Row
              key={`${grant.plugin}:${grant.capability}:${grant.resource ?? ''}`}
              title={`${nameOf(grant.plugin)}: ${meaning}${grant.supported ? '' : ` (${t('admin.engine.unsupported')})`}`}
              detail={unknownPermission(grant)}
              disabled={actions.busy}
              onRevoke={() => revokeGrant(grant)}
            />
          )
        })}
        {engine.approvals.map((approval) => {
          const title = used(approval)
          const isRepeated = engine.approvals.filter((other) => used(other) === title).length > 1
          return (
            <Row
              key={`${approval.consumerDigest}:${approval.interface}:${approval.providerDigest}`}
              title={title}
              detail={isRepeated ? approval.interface : null}
              disabled={actions.busy}
              onRevoke={() => revokeApproval(approval)}
            />
          )
        })}
      </ul>
    </Card>
  )
}
