import type { PluginCatalogItemView, PluginDetailView, PluginRegistryView, PluginStoreView } from '@/types/api'

export type State = {
  snapshot: PluginStoreView
  query: string
  installed: PluginCatalogItemView[]
  catalog: PluginCatalogItemView[]
  registries: PluginRegistryView[]
  editing: PluginDetailView | null
  preview: PluginCatalogItemView | null
  readme: string | null
  readmeLoading: boolean
  readmeFailed: boolean
  uploading: boolean
  syncingId: string | null
  busyId: string | null
}

export function initial(store: PluginStoreView): State {
  return {
    snapshot: store,
    query: '',
    installed: store.installed,
    catalog: store.catalog,
    registries: store.registries,
    editing: null,
    preview: null,
    readme: null,
    readmeLoading: false,
    readmeFailed: false,
    uploading: false,
    syncingId: null,
    busyId: null,
  }
}

export function currentSnapshot(state: State, store: PluginStoreView): State {
  if (state.snapshot === store) return state
  return { ...state, snapshot: store, installed: store.installed, catalog: store.catalog, registries: store.registries }
}

type Update = { values: Partial<State>; store: PluginStoreView }

export function merge(state: State, { values, store }: Update): State {
  return { ...currentSnapshot(state, store), ...values }
}

export function matches(item: PluginCatalogItemView, query: string): boolean {
  const searchable = [item.name, item.description, item.author, item.category].join(' ').toLocaleLowerCase()
  return query.split(/\s+/).every((word) => searchable.includes(word))
}
