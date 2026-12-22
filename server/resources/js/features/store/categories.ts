import { BookOpenIcon, CloudIcon, CodeIcon, FileTextIcon, FolderKanbanIcon, MessagesSquareIcon, PencilLineIcon, PlugIcon, ShapesIcon, type LucideIcon } from 'lucide-react'
import type { MessageKey, Translator } from '@/i18n'

type Known = { icon: LucideIcon; label: MessageKey }

const KNOWN: Readonly<Record<string, Known>> = {
  knowledge: { icon: BookOpenIcon, label: 'store.category.knowledge' },
  editors: { icon: PencilLineIcon, label: 'store.category.editors' },
  engineering: { icon: CodeIcon, label: 'store.category.engineering' },
  productivity: { icon: FolderKanbanIcon, label: 'store.category.productivity' },
  storage: { icon: CloudIcon, label: 'store.category.storage' },
  communication: { icon: MessagesSquareIcon, label: 'store.category.communication' },
  integration: { icon: PlugIcon, label: 'store.category.integration' },
  office: { icon: FileTextIcon, label: 'store.category.office' },
  other: { icon: ShapesIcon, label: 'store.category.misc' },
}

export function category(t: Translator, id: string): { label: string; icon: LucideIcon } {
  const known = Object.hasOwn(KNOWN, id) ? KNOWN[id] : undefined
  return known ? { icon: known.icon, label: t(known.label) } : { icon: ShapesIcon, label: id.charAt(0).toUpperCase() + id.slice(1) }
}

export function categoryHref(id: string): string {
  return `/store?category=${encodeURIComponent(id)}`
}
