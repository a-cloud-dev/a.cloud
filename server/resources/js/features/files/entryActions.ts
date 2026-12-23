import type { FileEntry } from '@/types/api'
import type { ViewKind } from './viewState'

export type ActionId =
  | 'open'
  | 'openWith'
  | 'preview'
  | 'download'
  | 'share'
  | 'star'
  | 'unstar'
  | 'rename'
  | 'move'
  | 'copy'
  | 'details'
  | 'trash'
  | 'restore'
  | 'purge'

export type ActionContext = { view: ViewKind; inFolder: boolean; hasApps?: (entry: FileEntry) => boolean }

export function availableActions(entries: readonly FileEntry[], context: ActionContext): ActionId[] {
  if (entries.length === 0) return []
  const single = entries.length === 1 ? entries[0] : undefined
  if (context.view === 'trash') {
    const actions: ActionId[] = ['restore']
    if (entries.every((entry) => entry.canDelete)) actions.push('purge')
    return actions
  }
  const actions: ActionId[] = []
  if (single) actions.push('open')
  if (single && context.hasApps?.(single)) actions.push('openWith', 'preview')
  actions.push('download')
  if (entries.every((entry) => entry.canShare)) actions.push('share')
  actions.push(entries.every((entry) => entry.isStarred) ? 'unstar' : 'star')
  const editable = context.inFolder && entries.every((entry) => entry.canEdit && !entry.isMount)
  if (single && editable) actions.push('rename')
  if (editable) actions.push('move')
  if (context.inFolder && entries.every((entry) => entry.canEdit)) actions.push('copy')
  if (single) actions.push('details')
  if (entries.every((entry) => entry.canDelete && !entry.isMount)) actions.push('trash')
  return actions
}
