import { CalendarDaysIcon, ChartColumnIcon, CircleCheckIcon, FolderIcon, InboxIcon, LayoutDashboardIcon, ListIcon, PuzzleIcon, SettingsIcon, StickyNoteIcon, TagIcon, UsersIcon } from 'lucide-react'
import type { PluginIcon } from '@a-cloud/ui/manifest'
import type { LucideIcon } from './Icon'

export const PLUGIN_ICON_GLYPHS: Record<PluginIcon, LucideIcon> = {
  app: PuzzleIcon,
  note: StickyNoteIcon,
  board: LayoutDashboardIcon,
  list: ListIcon,
  check: CircleCheckIcon,
  inbox: InboxIcon,
  calendar: CalendarDaysIcon,
  people: UsersIcon,
  folder: FolderIcon,
  chart: ChartColumnIcon,
  tag: TagIcon,
  settings: SettingsIcon,
}
