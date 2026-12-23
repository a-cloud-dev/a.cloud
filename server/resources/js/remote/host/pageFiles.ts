import type { Shown } from './session.ts'

export function targets(shown: Shown | null): string {
  return Object.entries(shown?.files ?? {})
    .map(([key, url]) => `${key} ${url.split('?')[0]}`)
    .sort()
    .join('\n')
}

export function fileAddress(files: Shown['files'], key: string | undefined): string | undefined {
  const url = key !== undefined && files && Object.hasOwn(files, key) ? files[key] : undefined
  return url?.startsWith('/') && !url.startsWith('//') ? url : undefined
}
