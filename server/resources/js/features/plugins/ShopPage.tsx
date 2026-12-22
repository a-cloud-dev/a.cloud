import { useReducer, useRef } from 'react'
import { router } from '@inertiajs/react'
import { RefreshCwIcon, UploadIcon } from 'lucide-react'
import type { PluginCatalogItemView, PluginDetailView, PluginRegistryView, PluginStoreView } from '@/types/api'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { Page } from '@/ui/Page'
import { PanelTabs } from '@/ui/PanelTabs'
import { notify, notifyError } from '@/ui/hooks/snackbar'
import { CatalogCard } from './CatalogCard'
import { PluginConfigDialog } from './PluginConfigDialog'
import { PluginPreviewDialog } from './PluginPreviewDialog'
import { RegistriesPanel } from './RegistriesPanel'
import { SuiteCard } from './SuiteCard'
import { UploadPluginDialog } from './UploadPluginDialog'
import { refusal, storeApi } from './storeApi'

type Tab = 'installed' | 'catalog' | 'registries'

type State = {
  tab: Tab
  installed: PluginCatalogItemView[]
  catalog: PluginCatalogItemView[]
  registries: PluginRegistryView[]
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

function initial(store: PluginStoreView): State {
  return {
    tab: 'installed',
    installed: store.installed,
    catalog: store.catalog,
    registries: store.registries,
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

export function ShopPage({ store }: { store: PluginStoreView }) {
  const t = useT()
  const [state, patch] = useReducer(merge, store, initial)
  const previewAbort = useRef<AbortController | null>(null)

  const refresh = () => router.reload({ only: ['store', 'pluginApps', 'pluginEditors', 'instance', 'access'] })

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
      const next = await storeApi.syncRegistry(registryId)
      patch({ syncingId: null, installed: next.installed, catalog: next.catalog, registries: next.registries })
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
      patch({ uploading: false, uploadOpen: false, installed: [...state.installed.filter((p) => p.builtin || p.id !== added.id), added] })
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
      const updated = await storeApi.toggle(item.id, enabled)
      patch({ busyId: null, installed: state.installed.map((p) => (p.id === item.id && p.builtin === item.builtin ? updated : p)) })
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
      patch({
        busyId: null,
        installed: state.installed.filter((p) => p.builtin || p.id !== item.id),
        catalog: state.catalog.map((p) => (p.id === item.id ? { ...p, installed: false, enabled: false } : p)),
      })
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
      patch({
        busyId: null,
        installed: [...state.installed.filter((p) => p.builtin || p.id !== installed.id), installed],
        catalog: state.catalog.map((p) =>
          p.id === installed.id ? { ...p, installed: true, enabled: true, hasUpdate: false, installedVersion: installed.version } : p,
        ),
      })
      notify(t('admin.store.installedOk', { name: installed.name }))
      refresh()
    } catch (cause) {
      patch({ busyId: null })
      notifyError(refusal(cause) ?? t('admin.store.installFailed'))
    }
  }

  const suiteIds = new Set(state.installed.filter((item) => item.builtin && item.author === 'a-cloud-dev/plugins').map((item) => item.id))
  const collections = new Map(state.installed.filter((item) => !item.builtin && suiteIds.has(item.id)).map((item) => [item.id, item]))
  const cards = state.installed.filter((item) => item.builtin || !collections.has(item.id))
  const primaryRegistry = state.registries[0] ?? null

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
          onChange={(next) => {
            if (next === 'installed' || next === 'catalog' || next === 'registries') patch({ tab: next })
          }}
          tabs={[
            { id: 'installed', label: `${t('admin.store.tab.installed')} (${cards.length})` },
            { id: 'catalog', label: `${t('admin.store.tab.catalog')} (${state.catalog.length})` },
            { id: 'registries', label: `${t('admin.store.tab.registries')} (${state.registries.length})` },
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
              />
            ))}
          </div>
        ) : null}

        {state.tab === 'catalog' ? (
          <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
            {state.catalog.length === 0 ? (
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
              state.catalog.map((item) => (
                <CatalogCard
                  key={`${item.registryId ?? ''}:${item.id}`}
                  item={item}
                  busy={state.busyId === item.id}
                  onInstall={(target) => void installFromCatalog(target)}
                  onPreview={(target) => void openPreview(target)}
                />
              ))
            )}
          </div>
        ) : null}

        {state.tab === 'registries' ? (
          <RegistriesPanel
            registries={state.registries}
            syncingId={state.syncingId}
            onAdded={(created) => {
              patch({ registries: [...state.registries.filter((r) => r.id !== created.id), created] })
              refresh()
            }}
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
