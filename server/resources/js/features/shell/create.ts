import { router } from '@inertiajs/react'
import type { LucideIcon } from '@/ui/Icon'
import type { MessageKey, Translator } from '@/i18n'
import { startIn } from '@/features/connect/light'
import { availableOfficeTemplates, createOffice, type OfficeEngineEditor } from '@/features/office/light'
import { canCreateDesign, createDesign, type DesignEditor } from '@/features/files/light'
import { openCreate } from '@/features/projects/light'
import { BookOpenIcon, CalendarPlusIcon, MailIcon, MessageSquarePlusIcon, PenToolIcon, SquareCheckBigIcon, UserPlusIcon, VideoIcon } from 'lucide-react'

type Context = { t: Translator; path: string }

export type Creation = { id: string; label: MessageKey; icon: LucideIcon; run: (context: Context) => void }

const ALL: readonly (Creation & { app?: string; calls?: boolean })[] = [
  { id: 'mail', app: 'mail', label: 'shell.new.mail', icon: MailIcon, run: () => startIn('mail', {}) },
  { id: 'chat', app: 'chat', label: 'shell.new.chat', icon: MessageSquarePlusIcon, run: () => startIn('chat', {}) },
  { id: 'meeting', app: 'meet', label: 'shell.new.meeting', icon: VideoIcon, calls: true, run: () => router.post('/meet', { title: '', lobby: true }) },
  { id: 'event', app: 'calendar', label: 'shell.new.event', icon: CalendarPlusIcon, run: () => router.visit('/calendar?new=1') },
  { id: 'wiki', app: 'wiki', label: 'shell.new.wiki', icon: BookOpenIcon, run: () => startIn('wiki', {}) },
  { id: 'contact', app: 'contacts', label: 'shell.new.contact', icon: UserPlusIcon, run: () => router.visit('/contacts?mode=new') },
  {
    id: 'issue',
    app: 'projects',
    label: 'shell.new.issue',
    icon: SquareCheckBigIcon,
    run: ({ path }) => {
      if (!path.startsWith('/projects')) router.visit('/projects')
      openCreate()
    },
  },
]

export function creations(calls: boolean, disabled: readonly string[] = [], editors: readonly (OfficeEngineEditor & Partial<DesignEditor>)[] = []): Creation[] {
  const office = disabled.includes('files') ? [] : availableOfficeTemplates(editors)
  const design: Creation[] = !disabled.includes('files') && canCreateDesign(editors)
    ? [{ id: 'design', label: 'shell.new.design', icon: PenToolIcon, run: ({ t }) => createDesign(t) }]
    : []
  return [
    ...design,
    ...office.map((template) => ({ id: template.id, label: template.label, icon: template.icon, run: ({ t }: Context) => createOffice(template, t) })),
    ...ALL.filter((entry) => (calls || entry.calls !== true) && (!entry.app || !disabled.includes(entry.app))),
  ]
}
