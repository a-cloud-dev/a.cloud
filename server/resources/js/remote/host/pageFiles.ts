import type { PluginRef } from './pluginRef.ts'
import type { Shown } from './session.ts'

export function targets(shown: Shown | null): string {
  return Object.entries(shown?.files ?? {})
    .map(([key, url]) => `${key} ${url.split('?')[0]}`)
    .sort()
    .join('\n')
}

export const filesOf = (told: unknown): Record<string, string> =>
  Object.fromEntries(Object.entries(typeof told === 'object' && told !== null ? told : {}).filter((file): file is [string, string] => typeof file[1] === 'string'))

export function fileAddress(files: Shown['files'], key: string | undefined): string | undefined {
  const url = key !== undefined && files && Object.hasOwn(files, key) ? files[key] : undefined
  return url?.startsWith('/') && !url.startsWith('//') ? url : undefined
}

export const assetAddress = ({ id, assets }: PluginRef, asset: string): string | null => (assets ? `/plugin-surface/${id}/${assets}/files/${asset}` : null)
