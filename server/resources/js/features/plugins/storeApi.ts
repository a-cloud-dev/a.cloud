import type { PluginCatalogItemView, PluginDetailView, PluginStoreView } from '@/types/api'
import { call, fetchText, HttpFailure } from '@/http/client'
import { sendBinary } from '@/http/xsrf'
import { UploadFailure } from '@/http/upload'

export const storeApi = {
  syncRegistry: (id: string) => call<PluginStoreView>('post', `/admin/store/registries/${encodeURIComponent(id)}/sync`),
  catalogReadme: (id: string, signal?: AbortSignal) =>
    fetchText(`/admin/store/catalog/${encodeURIComponent(id)}/readme`, signal),
  fetchReadme: (url: string, signal?: AbortSignal) => fetchText(url, signal),
  detail: (id: string) => call<PluginDetailView>('get', `/admin/store/${encodeURIComponent(id)}`),
  upload: (file: File, signature: string) =>
    sendBinary<PluginCatalogItemView>('/admin/store/upload', file, undefined, { 'X-Acloud-Signature': signature }),
  toggle: (id: string, enabled: boolean) =>
    call<PluginCatalogItemView>('put', `/admin/plugins/${encodeURIComponent(id)}/enabled`, { enabled }),
  remove: (id: string) => call('delete', `/admin/plugins/${encodeURIComponent(id)}`),
  install: (item: PluginCatalogItemView) =>
    call<PluginCatalogItemView>('post', `/admin/store/${encodeURIComponent(item.id)}/install`, {
      registryId: item.registryId,
      ...(item.runtime === 'component' ? {} : { minZoneId: item.minZone, grantedScopes: item.scopes }),
    }),
}

export function refusal(cause: unknown): string | null {
  return (cause instanceof HttpFailure || cause instanceof UploadFailure) && cause.status === 422 ? cause.message : null
}
