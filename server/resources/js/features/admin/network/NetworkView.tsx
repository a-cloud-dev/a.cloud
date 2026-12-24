import { useReducer } from 'react'
import { SaveIcon, ShieldCheckIcon } from 'lucide-react'
import type { ExposurePolicyView, NetworkAdminView, NetworkZoneView } from '@/types/api'
import { call } from '@/http/client'
import { useT } from '@/i18n'
import { Frame } from '@/ui/Box'
import { Button } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { Switch, TextField } from '@/ui/Fields'
import { Page } from '@/ui/Page'
import { Select, StatusChip, type SelectOption } from '@/ui/kit'
import { notify, notifyError } from '@/ui/hooks/snackbar'

const MANAGED_APPS = ['files', 'chat', 'contacts', 'mail', 'ai', 'admin'] as const

type ZoneDraft = {
  id: string
  label: string
  rank: string
  cidrs: string
  proxyHeaderValue: string
}

type PolicyDraft = {
  targetId: string
  minZoneId: string
  outsideUi: 'lock' | 'hide'
  maskMetadata: boolean
}

type State = {
  zones: ZoneDraft[]
  policies: PolicyDraft[]
  refused: string
  savingZones: boolean
  savingRefused: boolean
  savingPolicies: boolean
}

function zonesToDraft(zones: readonly NetworkZoneView[]): ZoneDraft[] {
  return zones.map((zone) => ({
    id: zone.id,
    label: zone.label,
    rank: String(zone.rank),
    cidrs: zone.cidrs.join(', '),
    proxyHeaderValue: zone.proxyHeaderValue,
  }))
}

function policiesToDraft(policies: readonly ExposurePolicyView[]): PolicyDraft[] {
  const byApp = new Map(policies.filter((p) => p.targetKind === 'app').map((p) => [p.targetId, p]))
  return MANAGED_APPS.map((app) => {
    const found = byApp.get(app)
    return {
      targetId: app,
      minZoneId: found?.minZoneId ?? 'public',
      outsideUi: found?.outsideUi === 'hide' ? 'hide' : 'lock',
      maskMetadata: found?.maskMetadata ?? false,
    }
  })
}

function initial(network: NetworkAdminView): State {
  return {
    zones: zonesToDraft(network.zones),
    policies: policiesToDraft(network.policies),
    refused: network.refused.join(', '),
    savingZones: false,
    savingRefused: false,
    savingPolicies: false,
  }
}

function listed(text: string): string[] {
  return text
    .split(',')
    .map((entry) => entry.trim())
    .filter(Boolean)
}

function merge(state: State, patch: Partial<State>): State {
  return { ...state, ...patch }
}

export function NetworkView({ network }: { network: NetworkAdminView }) {
  const t = useT()
  const [state, patch] = useReducer(merge, network, initial)

  const zoneOptions: SelectOption<string>[] = state.zones.map((zone) => ({
    value: zone.id,
    label: `${zone.label} (${zone.id})`,
  }))

  const outsideOptions: SelectOption<'lock' | 'hide'>[] = [
    { value: 'lock', label: t('admin.network.outside.lock') },
    { value: 'hide', label: t('admin.network.outside.hide') },
  ]

  const editZone = (index: number, next: Partial<ZoneDraft>) => {
    patch({
      zones: state.zones.map((zone, i) => (i === index ? { ...zone, ...next } : zone)),
    })
  }

  const editPolicy = (targetId: string, next: Partial<PolicyDraft>) => {
    patch({
      policies: state.policies.map((policy) => (policy.targetId === targetId ? { ...policy, ...next } : policy)),
    })
  }

  const saveZones = async () => {
    patch({ savingZones: true })
    try {
      const payload = {
        zones: state.zones.map((zone) => ({
          id: zone.id,
          label: zone.label.trim(),
          rank: Number.parseInt(zone.rank, 10) || 0,
          cidrs: listed(zone.cidrs),
          proxyHeaderValue: zone.proxyHeaderValue.trim(),
        })),
      }
      const updated = await call<NetworkAdminView>('put', '/admin/network/zones', payload)
      patch({ zones: zonesToDraft(updated.zones), savingZones: false })
      notify(t('admin.network.zonesSaved'))
    } catch {
      patch({ savingZones: false })
      notifyError(t('admin.network.saveFailed'))
    }
  }

  const saveRefused = async () => {
    patch({ savingRefused: true })
    try {
      const payload = { refused: listed(state.refused) }
      const updated = await call<NetworkAdminView>('put', '/admin/network/refused', payload)
      patch({ refused: updated.refused.join(', '), savingRefused: false })
      notify(t('admin.network.refusedSaved'))
    } catch {
      patch({ savingRefused: false })
      notifyError(t('admin.network.refusedFailed'))
    }
  }

  const savePolicies = async () => {
    patch({ savingPolicies: true })
    try {
      const payload = {
        policies: state.policies
          .filter((policy) => policy.minZoneId !== 'public' || policy.maskMetadata || policy.outsideUi === 'hide')
          .map((policy) => ({
            targetKind: 'app',
            targetId: policy.targetId,
            minZoneId: policy.minZoneId,
            outsideUi: policy.outsideUi,
            maskMetadata: policy.maskMetadata,
            allowCrossZoneWriteOnly: false,
          })),
      }
      const updated = await call<NetworkAdminView>('put', '/admin/network/policies', payload)
      patch({ policies: policiesToDraft(updated.policies), savingPolicies: false })
      notify(t('admin.network.policiesSaved'))
    } catch {
      patch({ savingPolicies: false })
      notifyError(t('admin.network.saveFailed'))
    }
  }

  return (
    <Page title={t('admin.network.title')} lead={t('admin.network.lead')}>
      <div className="flex flex-col gap-6">
        <Card title={t('admin.network.topology')}>
          <div className="flex flex-wrap items-center gap-3 text-sm">
            <StatusChip
              tone="success"
              icon={ShieldCheckIcon}
              label={`${t('admin.network.currentZone')}: ${network.currentZone.label} (${network.currentZone.id})`}
            />
            <StatusChip
              tone="neutral"
              label={network.boundByContainer ? t('admin.network.containerBound') : t('admin.network.dynamicZone')}
            />
            <StatusChip tone="neutral" label={`${t('admin.network.roles')}: ${network.roles.join(', ')}`} />
            <StatusChip tone="neutral" label={`${t('admin.network.blobs')}: ${network.blobBackend}`} />
            <StatusChip tone="neutral" label={`${t('admin.network.eventBus')}: ${network.eventBus}`} />
          </div>
        </Card>

        <Card title={t('admin.network.zones')} description={t('admin.network.zonesBody')}>
          <div className="flex flex-col gap-4">
            {state.zones.map((zone, index) => (
              <Frame key={zone.id} className="p-3">
                <div className="grid grid-cols-1 gap-3 md:grid-cols-12">
                  <div className="md:col-span-3">
                    <TextField
                      label={`${t('admin.network.zoneLabel')} (${zone.id})`}
                      value={zone.label}
                      onChange={(event) => editZone(index, { label: event.target.value })}
                    />
                  </div>
                  <div className="md:col-span-2">
                    <TextField
                      label={t('admin.network.zoneRank')}
                      value={zone.rank}
                      onChange={(event) => editZone(index, { rank: event.target.value })}
                    />
                  </div>
                  <div className="md:col-span-4">
                    <TextField
                      label={t('admin.network.zoneCidrs')}
                      value={zone.cidrs}
                      helper="10.8.0.0/16, 100.64.0.0/10"
                      onChange={(event) => editZone(index, { cidrs: event.target.value })}
                    />
                  </div>
                  <div className="md:col-span-3">
                    <TextField
                      label={t('admin.network.zoneHeader')}
                      value={zone.proxyHeaderValue}
                      onChange={(event) => editZone(index, { proxyHeaderValue: event.target.value })}
                    />
                  </div>
                </div>
              </Frame>
            ))}
            <div className="flex justify-end">
              <Button variant="filled" icon={SaveIcon} disabled={state.savingZones} onClick={saveZones}>
                {t('admin.network.saveZones')}
              </Button>
            </div>
          </div>
        </Card>

        <Card title={t('admin.network.refused')} description={t('admin.network.refusedBody')}>
          <div className="flex flex-col gap-4">
            <TextField
              label={t('admin.network.refusedNetworks')}
              value={state.refused}
              helper="203.0.113.0/24, 2001:db8:12::/48"
              onChange={(event) => patch({ refused: event.target.value })}
            />
            <div className="flex justify-end">
              <Button variant="filled" icon={SaveIcon} disabled={state.savingRefused} onClick={saveRefused}>
                {t('admin.network.saveRefused')}
              </Button>
            </div>
          </div>
        </Card>

        <Card title={t('admin.network.policies')} description={t('admin.network.policiesBody')}>
          <div className="flex flex-col gap-3">
            {state.policies.map((policy) => (
              <Frame key={policy.targetId} className="p-3">
                <div className="grid grid-cols-1 items-center gap-3 md:grid-cols-12">
                  <span className="text-sm font-medium md:col-span-2">{policy.targetId}</span>
                  <div className="md:col-span-3">
                    <Select
                      label={t('admin.network.minZone')}
                      value={policy.minZoneId}
                      options={zoneOptions}
                      field
                      onChange={(minZoneId) => editPolicy(policy.targetId, { minZoneId })}
                    />
                  </div>
                  <div className="md:col-span-3">
                    <Select
                      label={t('admin.network.outsideUi')}
                      value={policy.outsideUi}
                      options={outsideOptions}
                      field
                      onChange={(outsideUi) => editPolicy(policy.targetId, { outsideUi })}
                    />
                  </div>
                  <div className="md:col-span-4">
                    <Switch
                      label={t('admin.network.maskMetadata')}
                      checked={policy.maskMetadata}
                      onChange={(maskMetadata) => editPolicy(policy.targetId, { maskMetadata })}
                    />
                  </div>
                </div>
              </Frame>
            ))}
            <div className="flex justify-end">
              <Button variant="filled" icon={SaveIcon} disabled={state.savingPolicies} onClick={savePolicies}>
                {t('admin.network.savePolicies')}
              </Button>
            </div>
          </div>
        </Card>
      </div>
    </Page>
  )
}
