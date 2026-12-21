import type { PluginCatalogItemView, PluginDetailView, PluginRegistryView, PluginStoreView } from '@/types/api'
import type { PermissionReview } from './PluginPermissionsDialog'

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
  syncingId: string | null
  busyId: string | null
  permission: PermissionReview | null
}

export function initial(store: PluginStoreView): State {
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
    syncingId: null,
    busyId: null,
    permission: null,
  }
}

export function merge(state: State, patch: Partial<State>): State { return { ...state, ...patch } }
