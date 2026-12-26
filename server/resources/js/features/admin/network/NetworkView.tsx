import { ShieldCheckIcon } from 'lucide-react'
import type { NetworkAdminView } from '@/types/api'
import { useT } from '@/i18n'
import { Card } from '@/ui/Card'
import { Page } from '@/ui/Page'
import { StatusChip } from '@/ui/kit'
import { PoliciesCard } from './PoliciesCard'
import { RefusedCard } from './RefusedCard'
import { ZonesCard } from './ZonesCard'

export function NetworkView({ network }: { network: NetworkAdminView }) {
  const t = useT()
  return (
    <Page title={t('admin.network.title')} lead={t('admin.network.lead')}>
      <div className="flex flex-col gap-6">
        <Card title={t('admin.network.topology')}>
          <div className="flex flex-wrap items-center gap-3 text-sm">
            <StatusChip tone="success" icon={ShieldCheckIcon} label={`${t('admin.network.currentZone')}: ${network.currentZone.label} (${network.currentZone.id})`} />
            <StatusChip tone="neutral" label={network.boundByContainer ? t('admin.network.containerBound') : t('admin.network.dynamicZone')} />
            <StatusChip tone="neutral" label={`${t('admin.network.roles')}: ${network.roles.join(', ')}`} />
            <StatusChip tone="neutral" label={`${t('admin.network.blobs')}: ${network.blobBackend}`} />
            <StatusChip tone="neutral" label={`${t('admin.network.eventBus')}: ${network.eventBus}`} />
          </div>
        </Card>
        <ZonesCard zones={network.zones} />
        <RefusedCard refused={network.refused} />
        <PoliciesCard zones={network.zones} policies={network.policies} />
      </div>
    </Page>
  )
}
