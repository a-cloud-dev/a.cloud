import { useReducer, useRef } from 'react'
import { router } from '@inertiajs/react'
import { DownloadIcon, UploadIcon } from 'lucide-react'
import type { PluginCatalogItemView, PluginDetailView, PluginRegistryView, PluginStoreView } from '@/types/api'
import { call, fetchText } from '@/http/client'
import { sendBinary } from '@/http/xsrf'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { FilePicker } from '@/ui/FilePicker'
import { Page } from '@/ui/Page'
import { PanelTabs } from '@/ui/PanelTabs'
import { StatusChip } from '@/ui/kit'
import { notify, notifyError } from '@/ui/hooks/snackbar'
import { PluginConfigDialog } from './PluginConfigDialog'
import { PluginPreviewDialog } from './PluginPreviewDialog'
import { RegistriesPanel } from './RegistriesPanel'
import { SuiteCard } from './SuiteCard'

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
  uploading: boolean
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
    uploading: false,
    busyId: null,
  }
}

function merge(state: State, patch: Partial<State>): State {
  return { ...state, ...patch }
}

export function ShopPage({ store }: { store: PluginStoreView }) {
  const t = useT()
  const [state, patch] = useReducer(merge, store, initial)
  const fileRef = useRef<HTMLInputElement>(null)
  const previewAbort = useRef<AbortController | null>(null)

  const refresh = () => router.reload({ only: ['store'] })

  const closePreview = () => {
    previewAbort.current?.abort()
    previewAbort.current = null
    patch({ preview: null, readme: null, readmeLoading: false, readmeFailed: false })
  }

  const openPreview = async (item: PluginCatalogItemView) => {
    previewAbort.current?.abort()
    if (!item.readmeUrl) {
      patch({ preview: item, readme: null, readmeLoading: false, readmeFailed: false })
      return
    }
    const controller = new AbortController()
    previewAbort.current = controller
    patch({ preview: item, readme: null, readmeLoading: true, readmeFailed: false })
    try {
      const text = await fetchText(item.readmeUrl, controller.signal)
      patch({ readme: text, readmeLoading: false, readmeFailed: false })
    } catch {
      if (!controller.signal.aborted) {
        patch({ readme: null, readmeLoading: false, readmeFailed: true })
      }
    }
  }

  const openConfig = async (pluginId: string) => {
    patch({ busyId: pluginId })
    try {
      const detail = await call<PluginDetailView>('get', `/admin/store/${encodeURIComponent(pluginId)}`)
      patch({ busyId: null, editing: detail })
    } catch {
      patch({ busyId: null })
      notifyError(t('admin.store.loadFailed'))
    }
  }

  const onUpload = async (file: File | undefined) => {
    if (!file) return
    patch({ uploading: true })
    try {
      const added = await sendBinary<PluginCatalogItemView>('/admin/store/upload', file)
      patch({
        uploading: false,
        installed: [...state.installed.filter((p) => p.id !== added.id), added],
      })
      notify(t('admin.store.uploaded', { name: added.name }))
    } catch {
      patch({ uploading: false })
      notifyError(t('admin.store.uploadFailed'))
    }
  }

  const toggle = async (item: PluginCatalogItemView, enabled: boolean) => {
    if (item.builtin) return
    patch({ busyId: item.id })
    try {
      const updated = await call<PluginCatalogItemView>('put', `/admin/plugins/${encodeURIComponent(item.id)}/enabled`, { enabled })
      patch({
        busyId: null,
        installed: state.installed.map((p) => (p.id === item.id ? updated : p)),
      })
    } catch {
      patch({ busyId: null })
      notifyError(t('admin.store.saveFailed'))
    }
  }

  const remove = async (item: PluginCatalogItemView) => {
    patch({ busyId: item.id })
    try {
      await call('delete', `/admin/plugins/${encodeURIComponent(item.id)}`)
      patch({
        busyId: null,
        installed: state.installed.filter((p) => p.id !== item.id),
      })
      notify(t('admin.store.removed', { name: item.name }))
    } catch {
      patch({ busyId: null })
      notifyError(t('admin.store.saveFailed'))
    }
  }

  const installFromCatalog = async (item: PluginCatalogItemView) => {
    patch({ busyId: item.id })
    try {
      const installed = await call<PluginCatalogItemView>('post', `/admin/store/${encodeURIComponent(item.id)}/install`, {
        registryId: item.registryId,
        minZoneId: item.minZone,
        grantedScopes: item.scopes,
      })
      patch({
        busyId: null,
        installed: [...state.installed.filter((p) => p.id !== installed.id), installed],
      })
      notify(t('admin.store.installedOk', { name: installed.name }))
    } catch {
      patch({ busyId: null })
      notifyError(t('admin.store.installFailed'))
    }
  }

  return (
    <Page
      title={t('admin.store.title')}
      lead={t('admin.store.lead')}
      actions={
        <>
          <FilePicker ref={fileRef} accept=".acpkg" onFiles={(files) => void onUpload(files[0])} />
          <Button variant="filled" icon={UploadIcon} disabled={state.uploading} onClick={() => fileRef.current?.click()}>
            {t('admin.store.upload')}
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-5">
        <PanelTabs
          value={state.tab}
          onChange={(next) => {
            if (next === 'installed' || next === 'catalog' || next === 'registries') {
              patch({ tab: next })
            }
          }}
          tabs={[
            { id: 'installed', label: `${t('admin.store.tab.installed')} (${state.installed.length})` },
            { id: 'catalog', label: `${t('admin.store.tab.catalog')} (${state.catalog.length})` },
            { id: 'registries', label: `${t('admin.store.tab.registries')} (${state.registries.length})` },
          ]}
        />

        {state.tab === 'installed' ? (
          <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
            {state.installed.map((item) => (
              <SuiteCard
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
          <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
            {state.catalog.length === 0 ? (
              <Card title={t('admin.store.catalogEmpty')} description={t('admin.store.catalogEmptyBody')} />
            ) : (
              state.catalog.map((item) => (
                <Card key={`${item.registryId ?? ''}:${item.id}`} title={item.name} description={item.description}>
                  <div className="flex items-center justify-between gap-2">
                    <div className="flex flex-wrap gap-1.5">
                      <StatusChip tone="neutral" label={`v${item.version}`} />
                      <StatusChip tone="neutral" label={item.minZone} />
                    </div>
                    <Button
                      variant="filled"
                      compact
                      icon={DownloadIcon}
                      disabled={state.busyId === item.id}
                      onClick={() => void installFromCatalog(item)}
                    >
                      {t('admin.store.install')}
                    </Button>
                  </div>
                </Card>
              ))
            )}
          </div>
        ) : null}

        {state.tab === 'registries' ? (
          <RegistriesPanel
            registries={state.registries}
            onAdded={(created) => patch({ registries: [...state.registries.filter((r) => r.id !== created.id), created] })}
          />
        ) : null}
      </div>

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
