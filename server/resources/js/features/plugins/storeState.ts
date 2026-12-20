import { pluginDescription } from './pluginShowcase'
import type { PluginCatalogItemView, PluginDetailView, PluginRegistryView, PluginStoreView } from '@/types/api'

export type State = {
  snapshot: PluginStoreView
  query: string
  category: string
  installed: PluginCatalogItemView[]
  catalog: PluginCatalogItemView[]
  registries: PluginRegistryView[]
  editing: PluginDetailView | null
  uploading: boolean
  syncingId: string | null
  busyId: string | null
}

export function initial(store: PluginStoreView): State {
  return {
    snapshot: store,
    query: '',
    category: '',
    installed: store.installed,
    catalog: store.catalog,
    registries: store.registries,
    editing: null,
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

export function matches(item: PluginCatalogItemView, query: string, locale: string): boolean {
  const searchable = [item.name, pluginDescription(item, locale), item.description, item.author, item.category].join(' ').toLocaleLowerCase()
  return query.split(/\s+/).every((word) => searchable.includes(word))
}
