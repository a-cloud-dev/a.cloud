import { SaveIcon } from 'lucide-react'
import type { NetworkZoneView } from '@/types/api'
import { useT } from '@/i18n'
import { serverError } from '@/i18n/serverErrors'
import { Frame } from '@/ui/Box'
import { Button } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { TextField } from '@/ui/Fields'
import { useSettingsForm } from '@/ui/hooks/useSettingsForm'
import { listed, storedNetwork } from './network'

type ZoneDraft = {
  id: string
  label: string
  rank: string
  cidrs: string
  proxyHeaderValue: string
}

const draftOf = (zone: NetworkZoneView): ZoneDraft => ({ ...zone, rank: String(zone.rank), cidrs: zone.cidrs.join(', ') })

const requestOf = (zone: ZoneDraft): NetworkZoneView => ({
  id: zone.id,
  label: zone.label.trim(),
  rank: Number.parseInt(zone.rank, 10) || 0,
  cidrs: listed(zone.cidrs),
  proxyHeaderValue: zone.proxyHeaderValue.trim(),
})

export function ZonesCard({ zones }: { zones: readonly NetworkZoneView[] }) {
  const t = useT()
  const { data, setData, processing, save } = useSettingsForm({
    start: { zones: zones.map(draftOf) },
    address: '/admin/network/zones',
    saved: t('admin.network.zonesSaved'),
    request: (draft) => ({ zones: draft.zones.map(requestOf) }),
    settled: (draft, page) => {
      const stored = storedNetwork(page)
      return stored ? { zones: stored.zones.map(draftOf) } : draft
    },
    refused: (errors) => serverError(t, errors.zones) ?? t('admin.network.saveFailed'),
  })

  const edit = (id: string, next: Partial<ZoneDraft>) => setData((current) => ({ zones: current.zones.map((zone) => (zone.id === id ? { ...zone, ...next } : zone)) }))

  return (
    <Card title={t('admin.network.zones')} description={t('admin.network.zonesBody')}>
      <div className="flex flex-col gap-4">
        {data.zones.map((zone) => (
          <Frame key={zone.id} className="p-3">
            <div className="grid grid-cols-1 gap-3 md:grid-cols-12">
              <div className="md:col-span-3">
                <TextField label={`${t('admin.network.zoneLabel')} (${zone.id})`} value={zone.label} onChange={(event) => edit(zone.id, { label: event.target.value })} />
              </div>
              <div className="md:col-span-2">
                <TextField label={t('admin.network.zoneRank')} value={zone.rank} onChange={(event) => edit(zone.id, { rank: event.target.value })} />
              </div>
              <div className="md:col-span-4">
                <TextField label={t('admin.network.zoneCidrs')} value={zone.cidrs} helper="10.8.0.0/16, 100.64.0.0/10" onChange={(event) => edit(zone.id, { cidrs: event.target.value })} />
              </div>
              <div className="md:col-span-3">
                <TextField label={t('admin.network.zoneHeader')} value={zone.proxyHeaderValue} onChange={(event) => edit(zone.id, { proxyHeaderValue: event.target.value })} />
              </div>
            </div>
          </Frame>
        ))}
        <div className="flex justify-end">
          <Button variant="filled" icon={SaveIcon} disabled={processing} onClick={save}>
            {t('admin.network.saveZones')}
          </Button>
        </div>
      </div>
    </Card>
  )
}
