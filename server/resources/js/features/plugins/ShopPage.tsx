import { useReducer, useRef } from 'react'
import { router, usePage } from '@inertiajs/react'
import { RefreshCwIcon, UploadIcon } from 'lucide-react'
import type { PluginCatalogItemView, PluginStoreView } from '@/types/api'
import { useLocale, useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { SelectField } from '@/ui/Fields'
import { FilePicker } from '@/ui/FilePicker'
import { Page } from '@/ui/Page'
import { SearchField } from '@/ui/kit'
import { notify, notifyError } from '@/ui/hooks/snackbar'
import { CatalogCard } from './CatalogCard'
import { PluginConfigDialog } from './PluginConfigDialog'
import { PluginDetails } from './PluginDetails'
import { categoryLabel, pluginDetailsUrl, pluginFromUrl } from './pluginShowcase'
import { RegistriesPanel } from './RegistriesPanel'
import { SuiteCard } from './SuiteCard'
import { StoreNav, storeSection } from './StoreNav'
import { storeApi } from './storeApi'
import { currentSnapshot, initial, matches, merge, type State } from './storeState'


export function ShopPage({ store }: { store: PluginStoreView }) {
  const t = useT()
  const locale = useLocale()
  const { url } = usePage()
  const section = storeSection(url)
  const [local, dispatch] = useReducer(merge, store, initial)
  const state = currentSnapshot(local, store)
  const patch = (values: Partial<State>) => dispatch({ values, store })
  const fileRef = useRef<HTMLInputElement>(null)

  const refresh = () => router.reload({ only: ['store', 'pluginApps', 'pluginEditors', 'instance', 'access'] })

  const openPreview = (item: PluginCatalogItemView) => {
    router.visit(pluginDetailsUrl(section.href, item), { preserveState: true })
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

  const onUpload = async (file: File | undefined) => {
    if (!file) return
    patch({ uploading: true })
    try {
      const added = await storeApi.upload(file)
      patch({ uploading: false, installed: [...state.installed.filter((p) => p.builtin || p.id !== added.id), added] })
      notify(t('admin.store.uploaded', { name: added.name }))
      refresh()
    } catch {
      patch({ uploading: false })
      notifyError(t('admin.store.uploadFailed'))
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
        installed: [...state.installed.filter((p) => p.builtin !== installed.builtin || p.id !== installed.id), installed],
        catalog: state.catalog
          .filter((p) => !installed.builtin || p.id !== installed.id || !p.builtin)
          .map((p) =>
            p.id === installed.id && p.registryId === installed.registryId
              ? { ...p, installed: true, enabled: installed.enabled, hasUpdate: false, installedVersion: installed.version }
              : p,
          ),
      })
      notify(t('admin.store.installedOk', { name: installed.name }))
      refresh()
    } catch {
      patch({ busyId: null })
      notifyError(t('admin.store.installFailed'))
    }
  }

  const suiteIds = new Set(state.installed.filter((item) => item.builtin && item.author === 'a-cloud-dev/plugins').map((item) => item.id))
  const collections = new Map(state.installed.filter((item) => !item.builtin && suiteIds.has(item.id)).map((item) => [item.id, item]))
  const query = state.query.trim().toLocaleLowerCase()
  const cards = state.installed.filter((item) => item.builtin || !collections.has(item.id))
  const installed = cards.filter((item) => matches(item, query, locale))
  const categories = [...new Set(state.catalog.map((item) => item.category).filter(Boolean))]
  const catalog = state.catalog.filter((item) => (!state.category || item.category === state.category) && matches(item, query, locale))
  const detail = pluginFromUrl(url, state.installed, state.catalog)
  const firstParty = catalog.filter((item) => item.builtin)
  const registry = catalog.filter((item) => !item.builtin)
  const primaryRegistry = state.registries[0] ?? null
  const grid = 'grid min-w-0 grid-cols-1 gap-4 md:grid-cols-2 2xl:grid-cols-3'
  const renderCatalog = (item: PluginCatalogItemView) => (
    <CatalogCard
      key={`${item.registryId ?? ''}:${item.id}`}
      item={item}
      busy={state.busyId === item.id}
      onInstall={(target) => void installFromCatalog(target)}
      onPreview={(target) => void openPreview(target)}
    />
  )
  const emptySearch = <Card title={t('admin.store.noResults')} description={t('admin.store.noResultsBody')} />
  const syncButton = primaryRegistry ? (
    <Button variant="outlined" icon={RefreshCwIcon} disabled={state.syncingId !== null} onClick={() => void syncRegistry(primaryRegistry.id)}>
      {t('admin.store.syncCatalog')}
    </Button>
  ) : null

  if (detail.requested) {
    return (
      <Page title={t('admin.store.title')}>
        <div className="mx-auto w-full max-w-7xl">
          <StoreNav compact />
          {detail.item ? (
            <PluginDetails
              key={url}
              item={detail.item}
              backHref={section.href}
              busy={state.busyId === detail.item.id}
              canInstall={!detail.item.installed || detail.item.hasUpdate}
              onInstall={(item) => void installFromCatalog(item)}
            />
          ) : (
            <Card title={t('admin.store.details.unavailable')} actions={<Button href={section.href} variant="outlined">{t('admin.store.details.back')}</Button>} />
          )}
        </div>
      </Page>
    )
  }

  return (
    <Page
      title={t('admin.store.title')}
      actions={
        <>
          <FilePicker ref={fileRef} accept=".acpkg" onFiles={(files) => void onUpload(files[0])} />
          <Button variant="outlined" icon={UploadIcon} disabled={state.uploading} onClick={() => fileRef.current?.click()}>
            {t('admin.store.upload')}
          </Button>
        </>
      }
    >
      <div className="mx-auto flex w-full max-w-7xl flex-col gap-5">
        <StoreNav compact />
        <div className="flex flex-wrap items-end justify-between gap-3">
          <div className="min-w-0 flex-1">
            <h2 className="text-xl font-semibold">{t(section.label)}</h2>
            <p className="mt-1 text-sm text-muted-foreground">{t('admin.store.lead')}</p>
          </div>
          {section.id !== 'registries' ? (
            <div className="flex w-full flex-wrap items-end gap-2 sm:w-auto sm:flex-nowrap">
              <SearchField
                label={t('admin.store.search')}
                placeholder={t('admin.store.search')}
                clearLabel={t('search.clear')}
                value={state.query}
                onChange={(value) => patch({ query: value })}
                onClear={() => patch({ query: '' })}
              />
              {section.id === 'catalog' && categories.length > 1 ? (
                <SelectField label={t('admin.store.details.category')} value={state.category} onChange={(event) => patch({ category: event.target.value })}>
                  <option value="">{t('admin.store.uncategorized')}</option>
                  {categories.map((category) => {
                    const label = categoryLabel(category)
                    return <option key={category} value={category}>{label ? t(label) : category}</option>
                  })}
                </SelectField>
              ) : null}
              {section.id === 'catalog' && state.catalog.length > 0 ? syncButton : null}
            </div>
          ) : null}
        </div>

        {section.id === 'installed' ? (
          installed.length > 0 ? (
            <div className={grid}>
              {installed.map((item) => (
                <SuiteCard
                  collection={collections.get(item.id)}
                  key={`${item.builtin}:${item.id}`}
                  item={item}
                  busy={state.busyId === item.id}
                  onToggle={(target, enabled) => void toggle(target, enabled)}
                  onConfigure={(id) => void openConfig(id)}
                  onRemove={(target) => void remove(target)}
                  onPreview={(target) => void openPreview(target)}
                />
              ))}
            </div>
          ) : cards.length > 0 ? emptySearch : (
            <Card title={t('admin.store.installedEmpty')} description={t('admin.store.installedEmptyBody')} />
          )
        ) : null}

        {section.id === 'catalog' ? (
          state.catalog.length === 0 ? (
            <Card title={t('admin.store.catalogEmpty')} description={t('admin.store.catalogEmptyBody')} actions={syncButton} />
          ) : catalog.length === 0 ? emptySearch : (
            <div className="grid gap-6">
              {firstParty.length > 0 ? (
                <section aria-label={t('admin.store.fromAcloud')} className="grid gap-3">
                  <h3 className="text-base font-semibold">{t('admin.store.fromAcloud')}</h3>
                  <div className={grid}>{firstParty.map(renderCatalog)}</div>
                </section>
              ) : null}
              {registry.length > 0 ? (
                <section aria-label={t('admin.store.fromRegistries')} className="grid gap-3">
                  <h3 className="text-base font-semibold">{t('admin.store.fromRegistries')}</h3>
                  <div className={grid}>{registry.map(renderCatalog)}</div>
                </section>
              ) : null}
            </div>
          )
        ) : null}

        {section.id === 'registries' ? (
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
