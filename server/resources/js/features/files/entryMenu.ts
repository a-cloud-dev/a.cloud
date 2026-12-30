import type { Translator } from '@/i18n'
import type { MenuEntry } from '@/ui/Menu'
import type { ActionId } from './entryActions'
import { AppWindowIcon, ArchiveRestoreIcon, EyeIcon, CopyIcon, DownloadIcon, ExternalLinkIcon, FolderInputIcon, InfoIcon, PenLineIcon, StarIcon, Trash2Icon, TrashIcon, UserPlusIcon } from 'lucide-react'

const LABELS: Record<ActionId, Parameters<Translator>[0]> = {
  open: 'files.action.open',
  openWith: 'files.action.openWith',
  preview: 'files.action.preview',
  download: 'files.action.download',
  share: 'files.action.share',
  star: 'files.action.star',
  unstar: 'files.action.unstar',
  rename: 'files.action.rename',
  move: 'files.action.move',
  copy: 'files.action.copy',
  details: 'files.action.details',
  trash: 'files.action.trash',
  restore: 'files.action.restore',
  purge: 'files.action.purge',
}

const ICONS = {
  open: ExternalLinkIcon,
  openWith: AppWindowIcon,
  preview: EyeIcon,
  download: DownloadIcon,
  share: UserPlusIcon,
  star: StarIcon,
  unstar: StarIcon,
  rename: PenLineIcon,
  move: FolderInputIcon,
  copy: CopyIcon,
  details: InfoIcon,
  trash: Trash2Icon,
  restore: ArchiveRestoreIcon,
  purge: TrashIcon,
} as const

const SHORTCUTS: Partial<Record<ActionId, string>> = { rename: 'F2', trash: 'Del', details: 'I' }

const GROUPS: readonly (readonly ActionId[])[] = [
  ['open', 'openWith', 'preview', 'download', 'share'],
  ['star', 'unstar', 'rename', 'move', 'copy'],
  ['details'],
  ['trash', 'restore', 'purge'],
]

export function actionLabel(t: Translator, action: ActionId): string {
  return t(LABELS[action])
}

export function actionIcon(action: ActionId) {
  return ICONS[action]
}

const ON_BAR: readonly ActionId[] = ['share', 'download', 'move', 'star', 'unstar', 'restore', 'trash', 'purge']

export const barActions = (actions: readonly ActionId[]): ActionId[] => ON_BAR.filter((action) => actions.includes(action))

export function buildMenu(actions: readonly ActionId[], t: Translator, run: (action: ActionId) => void, begins: readonly MenuEntry[] = []): MenuEntry[] {
  const entries: MenuEntry[] = []
  GROUPS.forEach((group, index) => {
    const items = group.filter((action) => actions.includes(action))
    if (items.length === 0) return
    if (entries.length > 0) entries.push({ kind: 'separator', id: `sep-${index}` })
    for (const action of items) {
      entries.push({
        id: action,
        label: actionLabel(t, action),
        icon: ICONS[action],
        shortcut: SHORTCUTS[action],
        danger: action === 'purge',
        onSelect: () => run(action),
      })
    }
    if (index === 0) entries.push(...begins)
  })
  return entries
}
