import type { KeyboardEvent } from 'react'
import { router } from '@inertiajs/react'
import type { FileEntry, Openers } from '@/types/api'
import { openByApp, openWith } from '@/features/opening/light'
import { triggerDownload } from '@/http/download'
import { tNow } from '@/i18n'
import { notifyError } from '@/ui/dom/snackbar'
import { urls } from '@/http/url'
import type { ActionId } from './entryActions'
import { availableActions } from './entryActions'
import type { OpenDialog } from './dialogState'
import { copyEntries, restoreEntries, starEntries, trashEntries } from './lateVisits'
import type { ViewParams, ViewKind } from './viewState'

export type CommandContext = {
  view: ViewKind
  parentId: number | null
  openers: Openers | undefined
  selected: readonly FileEntry[]
  allIds: readonly number[]
  openDialog: (dialog: OpenDialog) => void
  setParams: (changes: Partial<Record<keyof ViewParams, string | number | null>>, push?: boolean) => void
  selectAll: (ids: readonly number[]) => void
  clear: () => void
}

function downloadTogether(entries: readonly FileEntry[]): void {
  void import('@/http/archive')
    .then(({ downloadArchive }) => downloadArchive(entries.map((entry) => entry.id)))
    .catch(() => 'error.network' as const)
    .then((problem) => {
      if (problem) notifyError(tNow(problem))
    })
}

export function perform(context: CommandContext, action: ActionId, entries: readonly FileEntry[]): void {
  const [first] = entries
  switch (action) {
    case 'open':
      if (!first) return
      if (first.isDir) router.visit(urls.folder(first.id))
      else if (!openByApp(context.openers, first)) context.setParams({ open: first.id }, true)
      return
    case 'openWith':
      if (first) openWith.set({ entry: first })
      return
    case 'preview':
      if (first) context.setParams({ open: first.id }, true)
      return
    case 'download':
      if (first && entries.length === 1 && !first.isDir) triggerDownload(urls.content(first.id, true))
      else if (first) downloadTogether(entries)
      return
    case 'share':
      if (entries.length > 1) context.openDialog({ kind: 'shareMany', entries })
      else if (first) context.openDialog({ kind: 'share', entry: first })
      return
    case 'star':
      starEntries(entries, true)
      return
    case 'unstar':
      starEntries(entries, false)
      return
    case 'rename':
      if (first) context.openDialog({ kind: 'rename', entry: first })
      return
    case 'move':
      context.openDialog({ kind: 'transfer', entries, mode: 'move' })
      return
    case 'copy':
      if (context.parentId !== null) copyEntries(entries, context.parentId, true)
      return
    case 'details':
      context.setParams({ panel: 'details' })
      return
    case 'trash':
      trashEntries(entries)
      context.clear()
      return
    case 'restore':
      restoreEntries(entries)
      context.clear()
      return
    case 'purge':
      context.openDialog({ kind: 'purge', entries })
      return
  }
}

function hasModifier(event: KeyboardEvent): boolean {
  return event.metaKey || event.ctrlKey || event.altKey
}

export function shortcut(context: CommandContext, event: KeyboardEvent): void {
  const actions = availableActions(context.selected, { view: context.view, inFolder: context.parentId !== null })
  const run = (action: ActionId) => {
    if (!actions.includes(action)) return
    event.preventDefault()
    perform(context, action, context.selected)
  }
  if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 'a') {
    event.preventDefault()
    context.selectAll(context.allIds)
    return
  }
  if (hasModifier(event)) return
  switch (event.key) {
    case 'Enter':
      run('open')
      return
    case 'Delete':
    case 'Backspace':
      run(context.view === 'trash' ? 'purge' : 'trash')
      return
    case 'F2':
      run('rename')
      return
    case 's':
    case 'S':
      run(actions.includes('unstar') ? 'unstar' : 'star')
      return
    case 'i':
    case 'I':
      run('details')
      return
    case 'Escape':
      context.clear()
      return
    default:
      return
  }
}
