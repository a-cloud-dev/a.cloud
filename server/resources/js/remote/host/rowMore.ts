import { FolderIcon, IndentDecreaseIcon, IndentIncreaseIcon, PenLineIcon, XIcon } from 'lucide-react'
import type { useT } from '@/i18n'
import type { MenuEntry } from '@/ui/Menu'

type RowMore = { place?: () => void; indent?: (into: boolean) => void; indented: boolean; remove?: () => void }

export const moreOf =
  (t: ReturnType<typeof useT>, { place, indent, indented, remove }: RowMore) =>
  (rename: (() => void) | undefined): MenuEntry[] => {
    const entries: MenuEntry[] = []
    if (place) entries.push({ id: 'host:files', label: t('plugin.file.inFiles'), icon: FolderIcon, onSelect: place })
    if (rename) entries.push({ id: 'host:rename', label: t('files.action.rename'), icon: PenLineIcon, shortcut: 'F2', onSelect: rename })
    if (indent && !indented) entries.push({ id: 'host:in', label: t('plugin.list.in'), icon: IndentIncreaseIcon, shortcut: '\u21e7\u2192', onSelect: () => indent(true) })
    if (indent && indented) entries.push({ id: 'host:out', label: t('plugin.list.out'), icon: IndentDecreaseIcon, shortcut: '\u21e7\u2190', onSelect: () => indent(false) })
    if (remove) entries.push({ id: 'host:remove', label: t('store.keys.remove'), icon: XIcon, danger: true, onSelect: remove })
    return entries
  }
