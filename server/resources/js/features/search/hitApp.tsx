import type { ReactElement } from 'react'
import type { SearchHit } from '@/types/api'
import { currentEntry, useInstalledApps } from '@/apps/installed'
import { AppMark } from '@/ui/AppMark'
import { EntryMark } from '@/ui/EntryMark'
import { FileTypeIcon } from '@/ui/FileTypeIcon'
import { Icon } from '@/ui/Icon'
import { KIND_ICON } from './kinds'

type Origin = { mark: ReactElement; where: string }

const MARK_PIXELS = 16

export function useOrigin(): (hit: SearchHit) => Origin {
  const installed = useInstalledApps()
  return (hit) => {
    if (hit.kind === 'file') return { mark: <FileTypeIcon mime="" name={hit.title} isDir={false} size={MARK_PIXELS} />, where: hit.path }
    const glyph = <Icon icon={KIND_ICON[hit.kind]} size={MARK_PIXELS} className="shrink-0 text-muted-foreground" />
    if (hit.kind !== 'plugin') return { mark: glyph, where: hit.path }
    const [path = ''] = hit.open.split(/[?#]/)
    const app = installed.find(({ id }) => path === `/apps/${id}` || path.startsWith(`/apps/${id}/`))
    if (!app) return { mark: glyph, where: '' }
    const entry = currentEntry(app.apps, path)
    if (entry) return { mark: <EntryMark icon={entry.icon} size={MARK_PIXELS} />, where: entry.name }
    return { mark: <AppMark src={app.logo} size={MARK_PIXELS} />, where: app.name }
  }
}
