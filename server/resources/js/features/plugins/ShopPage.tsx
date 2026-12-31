import { useReducer, useState } from 'react'
import { router, usePage } from '@inertiajs/react'
import type { ComponentEngineView, PluginStoreView } from '@/types/api'
import { loadTexts, useT } from '@/i18n'
import { Page } from '@/ui/Page'
import { Tabs } from '@/ui/Tabs'
import { lazyView } from '@/ui/lazyView'
import { notify, notifyError } from '@/ui/dom/snackbar'
import { RegistriesPanel } from './RegistriesPanel'

const EnginePanel = lazyView(() => Promise.all([import('./engine/EnginePanel'), loadTexts(['engine'])]).then(([module]) => module.EnginePanel))

const TABS = ['registries', 'engine'] as const

type Tab = (typeof TABS)[number]

const tabNamed = (name: string | null): Tab => TABS.find((tab) => tab === name) ?? 'registries'

export function ShopPage({ store, engine }: { store: PluginStoreView; engine: ComponentEngineView }) {
  const t = useT()
  const { url } = usePage()
  const [tab, selectTab] = useReducer(
    (_: Tab, next: string) => tabNamed(next),
    url,
    (address) => tabNamed(new URLSearchParams(address.split('?')[1]).get('tab')),
  )
  const [syncingId, setSyncingId] = useState<string | null>(null)

  const syncRegistry = (registryId: string) =>
    router.post(`/admin/store/registries/${encodeURIComponent(registryId)}/sync`, {}, {
      preserveScroll: true,
      onStart: () => setSyncingId(registryId),
      onSuccess: () => notify(t('admin.store.synced')),
      onError: () => notifyError(t('admin.store.syncFailed')),
      onFinish: () => setSyncingId(null),
    })

  return (
    <Page title={t('admin.store.title')} tab={t('admin.nav.store')} lead={t('admin.store.lead')}>
      <div className="flex flex-col gap-5">
        <Tabs
          value={tab}
          onChange={selectTab}
          label={t('admin.store.title')}
          tabs={[
            { id: 'registries', label: `${t('admin.store.tab.registries')} (${store.registries.length})` },
            { id: 'engine', label: t('admin.engine.tab') },
          ]}
        />
        {tab === 'engine' ? (
          <EnginePanel engine={engine} />
        ) : (
          <RegistriesPanel registries={store.registries} syncingId={syncingId} onSync={syncRegistry} />
        )}
      </div>
    </Page>
  )
}
