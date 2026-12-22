import { useReducer, useRef } from 'react'
import { router, usePage } from '@inertiajs/react'
import { RefreshCwIcon, UploadIcon } from 'lucide-react'
import type { ComponentEngineView, PluginCatalogItemView, PluginDetailView, PluginStoreView } from '@/types/api'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { Page } from '@/ui/Page'
import { PanelTabs } from '@/ui/PanelTabs'
import { notify, notifyError } from '@/ui/hooks/snackbar'
import { CatalogCard } from './CatalogCard'
import { EnginePanel } from './engine/EnginePanel'
import { pluginState } from './engine/pluginState'
import { PluginConfigDialog } from './PluginConfigDialog'
import { PluginPreviewDialog } from './PluginPreviewDialog'
import { RegistriesPanel } from './RegistriesPanel'
import { SuiteCard } from './SuiteCard'
import { UploadPluginDialog } from './UploadPluginDialog'
import { refusal, storeApi } from './storeApi'

const TABS = ['installed', 'catalog', 'registries', 'engine'] as const

type Tab = (typeof TABS)[number]

const tabNamed = (name: string | null): Tab => TABS.find((tab) => tab === name) ?? 'installed'

type State = {
  tab: Tab
  editing: PluginDetailView | null
  preview: PluginCatalogItemView | null
  readme: string | null
  readmeLoading: boolean
  readmeFailed: boolean
  uploadOpen: boolean
  uploading: boolean
  syncingId: string | null
  busyId: string | null
}

function initial(tab: Tab): State {
  return {
    tab,
    editing: null,
    preview: null,
    readme: null,
    readmeLoading: false,
    readmeFailed: false,
    uploadOpen: false,
    uploading: false,
    syncingId: null,
    busyId: null,
  }
}

function merge(state: State, patch: Partial<State>): State {
  return { ...state, ...patch }
}

export function ShopPage({ store, engine }: { store: PluginStoreView; engine: ComponentEngineView }) {
  const t = useT()
  const { url } = usePage()
  const [state, patch] = useReducer(merge, tabNamed(new URLSearchParams(url.split('?')[1]).get('tab')), initial)
  const previewAbort = useRef<AbortController | null>(null)

  const refresh = () => router.reload({ only: ['store', 'engine', 'pluginApps', 'pluginEditors', 'instance', 'access'] })

  const closePreview = () => {
    previewAbort.current?.abort()
    previewAbort.current = null
    patch({ preview: null, readme: null, readmeLoading: false, readmeFailed: false })
  }

  const openPreview = async (item: PluginCatalogItemView) => {
    previewAbort.current?.abort()
    if (!item.readmeUrl && !item.registryId) {
      patch({ preview: item, readme: null, readmeLoading: false, readmeFailed: false })
      return
    }
    const controller = new AbortController()
    previewAbort.current = controller
    patch({ preview: item, readme: null, readmeLoading: true, readmeFailed: false })
    try {
      const text = item.readmeUrl
        ? await storeApi.fetchReadme(item.readmeUrl, controller.signal)
        : await storeApi.catalogReadme(item.id, controller.signal)
      patch({ readme: text, readmeLoading: false, readmeFailed: false })
    } catch {
      if (!controller.signal.aborted) {
        patch({ readme: null, readmeLoading: false, readmeFailed: true })
      }
    }
  }

  const syncRegistry = async (registryId: string) => {
    patch({ syncingId: registryId })
    try {
      await storeApi.syncRegistry(registryId)
      patch({ syncingId: null })
      refresh()
      notify(t('admin.store.synced'))
    } catch {
      patch({ syncingId: null })
      notifyError(t('admin.store.syncFailed'))
    }
  }

  const openConfig = async (pluginId: string) => {
    patch({ busyId: pluginId })
    try {
      patch({ busyId: null, editing: await storeApi.detail(pluginId) })
    } catch {
      patch({ busyId: null })
      notifyError(t('admin.store.loadFailed'))
    }
  }

  const onUpload = async (file: File, signature: string) => {
    patch({ uploading: true })
    try {
      const added = await storeApi.upload(file, signature)
      patch({ uploading: false, uploadOpen: false })
      notify(t('admin.store.uploaded', { name: added.name }))
      refresh()
    } catch (cause) {
      patch({ uploading: false })
      notifyError(refusal(cause) ?? t('admin.store.uploadFailed'))
    }
  }

  const toggle = async (item: PluginCatalogItemView, enabled: boolean) => {
    const toggleableFirstParty = item.builtin && item.author === 'a-cloud-dev/plugins'
    if (item.builtin && !toggleableFirstParty) return
    patch({ busyId: item.id })
    try {
      await storeApi.toggle(item.id, enabled)
      patch({ busyId: null })
      refresh()
    } catch {
      patch({ busyId: null })
      notifyError(t('admin.store.saveFailed'))
    }
  }

  const remove = async (item: PluginCatalogItemView) => {
    patch({ busyId: item.id })
    try {
      await storeApi.remove(item.id)
      patch({ busyId: null })
      notify(t('admin.store.removed', { name: item.name }))
      refresh()
    } catch {
      patch({ busyId: null })
      notifyError(t('admin.store.saveFailed'))
    }
  }

  const installFromCatalog = async (item: PluginCatalogItemView) => {
    patch({ busyId: item.id })
    try {
      const installed = await storeApi.install(item)
      patch({ busyId: null })
      notify(t('admin.store.installedOk', { name: installed.name }))
      refresh()
    } catch (cause) {
      patch({ busyId: null })
      notifyError(refusal(cause) ?? t('admin.store.installFailed'))
    }
  }

  const suiteIds = new Set(store.installed.filter((item) => item.builtin && item.author === 'a-cloud-dev/plugins').map((item) => item.id))
  const collections = new Map(store.installed.filter((item) => !item.builtin && suiteIds.has(item.id)).map((item) => [item.id, item]))
  const cards = store.installed.filter((item) => item.builtin || !collections.has(item.id))
  const primaryRegistry = store.registries[0] ?? null
  const componentOf = (item: PluginCatalogItemView) => (item.runtime === 'component' && item.installed ? pluginState(engine, item.id) : undefined)

  return (
    <Page
      title={t('admin.store.title')}
      lead={t('admin.store.lead')}
      actions={
        <>
          {primaryRegistry ? (
            <Button variant="outlined" icon={RefreshCwIcon} disabled={state.syncingId !== null} onClick={() => void syncRegistry(primaryRegistry.id)}>
              {t('admin.store.syncCatalog')}
            </Button>
          ) : null}
          <Button variant="filled" icon={UploadIcon} onClick={() => patch({ uploadOpen: true })}>
            {t('admin.store.upload')}
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-5">
        <PanelTabs
          value={state.tab}
          onChange={(next) => patch({ tab: tabNamed(next) })}
          tabs={[
            { id: 'installed', label: `${t('admin.store.tab.installed')} (${cards.length})` },
            { id: 'catalog', label: `${t('admin.store.tab.catalog')} (${store.catalog.length})` },
            { id: 'registries', label: `${t('admin.store.tab.registries')} (${store.registries.length})` },
            { id: 'engine', label: t('admin.engine.tab') },
          ]}
        />

        {state.tab === 'installed' ? (
          <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
            {cards.map((item) => (
              <SuiteCard
                collection={collections.get(item.id)}
                key={item.id}
                item={item}
                busy={state.busyId === item.id}
                onToggle={(target, enabled) => void toggle(target, enabled)}
                onConfigure={(id) => void openConfig(id)}
                onRemove={(target) => void remove(target)}
                onPreview={(target) => void openPreview(target)}
                onManage={() => patch({ tab: 'engine' })}
                component={componentOf(item)}
              />
            ))}
          </div>
        ) : null}

        {state.tab === 'catalog' ? (
          <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
            {store.catalog.length === 0 ? (
              <Card
                title={t('admin.store.catalogEmpty')}
                description={t('admin.store.catalogEmptyBody')}
                actions={
                  primaryRegistry ? (
                    <Button variant="filled" compact icon={RefreshCwIcon} disabled={state.syncingId !== null} onClick={() => void syncRegistry(primaryRegistry.id)}>
                      {t('admin.store.syncCatalog')}
                    </Button>
                  ) : undefined
                }
              />
            ) : (
              store.catalog.map((item) => (
                <CatalogCard
                  key={`${item.registryId ?? ''}:${item.id}`}
                  item={item}
                  busy={state.busyId === item.id}
                  onInstall={(target) => void installFromCatalog(target)}
                  onPreview={(target) => void openPreview(target)}
                  component={componentOf(item)}
                />
              ))
            )}
          </div>
        ) : null}

        {state.tab === 'engine' ? <EnginePanel engine={engine} /> : null}

        {state.tab === 'registries' ? (
          <RegistriesPanel
            registries={store.registries}
            syncingId={state.syncingId}
            onAdded={refresh}
            onSync={(id) => void syncRegistry(id)}
          />
        ) : null}
      </div>

      {state.uploadOpen ? (
        <UploadPluginDialog
          busy={state.uploading}
          onClose={() => patch({ uploadOpen: false })}
          onUpload={(file, signature) => void onUpload(file, signature)}
        />
      ) : null}

      {state.preview ? (
        <PluginPreviewDialog
          key={state.preview.id}
          item={state.preview}
          readme={state.readme}
          readmeLoading={state.readmeLoading}
          readmeFailed={state.readmeFailed}
          onClose={closePreview}
        />
      ) : null}

      {state.editing ? (
        <PluginConfigDialog
          key={state.editing.plugin.id}
          detail={state.editing}
          onClose={() => patch({ editing: null })}
          onSaved={refresh}
        />
      ) : null}
    </Page>
  )
}
