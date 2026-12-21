import type { PluginCatalogItemView, PluginDetailView, PluginStoreView, PluginUploadInspection } from '@/types/api'
import { call, fetchText } from '@/http/client'
import { sendBinary } from '@/http/xsrf'

export const storeApi = {
  syncRegistry: (id: string) => call<PluginStoreView>('post', `/admin/store/registries/${encodeURIComponent(id)}/sync`),
  catalogReadme: (id: string, signal?: AbortSignal) =>
    fetchText(`/admin/store/catalog/${encodeURIComponent(id)}/readme`, signal),
  fetchReadme: (url: string, signal?: AbortSignal) => fetchText(url, signal),
  detail: (id: string) => call<PluginDetailView>('get', `/admin/store/${encodeURIComponent(id)}`),
  inspectUpload: (file: File) => sendBinary<PluginUploadInspection>('/admin/store/upload/inspect', file),
  upload: (file: File, scopes: string[]) => sendBinary<PluginCatalogItemView>('/admin/store/upload', file, undefined, { 'x-acloud-granted-scopes': JSON.stringify(scopes) }),
  toggle: (id: string, enabled: boolean) =>
    call<PluginCatalogItemView>('put', `/admin/plugins/${encodeURIComponent(id)}/enabled`, { enabled }),
  remove: (id: string) => call('delete', `/admin/plugins/${encodeURIComponent(id)}`),
  install: (item: PluginCatalogItemView, scopes: string[]) =>
    call<PluginCatalogItemView>('post', `/admin/store/${encodeURIComponent(item.id)}/install`, {
      registryId: item.registryId,
      minZoneId: item.installed ? undefined : item.minZone,
      grantedScopes: scopes,
    }),
}

export function isStore(value: unknown): value is Pick<PluginStoreView, 'installed' | 'catalog' | 'registries'> {
  return typeof value === 'object' && value !== null
    && 'installed' in value && Array.isArray(value.installed)
    && 'catalog' in value && Array.isArray(value.catalog)
    && 'registries' in value && Array.isArray(value.registries)
}
