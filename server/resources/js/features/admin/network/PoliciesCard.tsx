import { useForm } from '@inertiajs/react'
import { SaveIcon } from 'lucide-react'
import type { ExposurePolicyView, NetworkAdminView } from '@/types/api'
import { useT } from '@/i18n'
import { serverError } from '@/i18n/serverErrors'
import { Frame } from '@/ui/Box'
import { Button } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { Switch } from '@/ui/Fields'
import { Select, type SelectOption } from '@/ui/kit'
import { notify, notifyError } from '@/ui/dom/snackbar'
import { storedNetwork } from './network'

const MANAGED_APPS = ['files', 'people', 'ai', 'admin'] as const

type PolicyDraft = {
  targetId: string
  minZoneId: string
  outsideUi: 'lock' | 'hide'
  maskMetadata: boolean
}

function draftsOf(policies: readonly ExposurePolicyView[]): PolicyDraft[] {
  const byApp = new Map(policies.filter((policy) => policy.targetKind === 'app').map((policy) => [policy.targetId, policy]))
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

const isRestricted = (policy: PolicyDraft) => policy.minZoneId !== 'public' || policy.maskMetadata || policy.outsideUi === 'hide'

const requestOf = (policy: PolicyDraft): ExposurePolicyView => ({ ...policy, targetKind: 'app', allowCrossZoneWriteOnly: false })

export function PoliciesCard({ zones, policies }: Pick<NetworkAdminView, 'zones' | 'policies'>) {
  const t = useT()
  const { data, setData, transform, put, processing } = useForm({ policies: draftsOf(policies) })

  const zoneOptions: SelectOption<string>[] = zones.map((zone) => ({ value: zone.id, label: `${zone.label} (${zone.id})` }))
  const outsideOptions: SelectOption<'lock' | 'hide'>[] = [
    { value: 'lock', label: t('admin.network.outside.lock') },
    { value: 'hide', label: t('admin.network.outside.hide') },
  ]

  const edit = (targetId: string, next: Partial<PolicyDraft>) =>
    setData((current) => ({ policies: current.policies.map((policy) => (policy.targetId === targetId ? { ...policy, ...next } : policy)) }))

  const save = () => {
    transform((draft) => ({ policies: draft.policies.filter(isRestricted).map(requestOf) }))
    put('/admin/network/policies', {
      preserveScroll: true,
      onSuccess: (page) => {
        const stored = storedNetwork(page)
        if (stored) setData({ policies: draftsOf(stored.policies) })
        notify(t('admin.network.policiesSaved'))
      },
      onError: (errors) => notifyError(serverError(t, errors.policies) ?? t('admin.network.saveFailed')),
    })
  }

  return (
    <Card title={t('admin.network.policies')} description={t('admin.network.policiesBody')}>
      <div className="flex flex-col gap-3">
        {data.policies.map((policy) => (
          <Frame key={policy.targetId} className="p-3">
            <div className="grid grid-cols-1 items-center gap-3 md:grid-cols-12">
              <span className="text-sm font-medium md:col-span-2">{policy.targetId}</span>
              <div className="md:col-span-3">
                <Select label={t('admin.network.minZone')} value={policy.minZoneId} options={zoneOptions} field onChange={(minZoneId) => edit(policy.targetId, { minZoneId })} />
              </div>
              <div className="md:col-span-3">
                <Select label={t('admin.network.outsideUi')} value={policy.outsideUi} options={outsideOptions} field onChange={(outsideUi) => edit(policy.targetId, { outsideUi })} />
              </div>
              <div className="md:col-span-4">
                <Switch label={t('admin.network.maskMetadata')} checked={policy.maskMetadata} onChange={(maskMetadata) => edit(policy.targetId, { maskMetadata })} />
              </div>
            </div>
          </Frame>
        ))}
        <div className="flex justify-end">
          <Button variant="filled" icon={SaveIcon} disabled={processing} onClick={save}>
            {t('admin.network.savePolicies')}
          </Button>
        </div>
      </div>
    </Card>
  )
}
