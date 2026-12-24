import { useState, type ReactNode } from 'react'
import { router, usePage } from '@inertiajs/react'
import { BellIcon, LayoutGridIcon, SparklesIcon } from 'lucide-react'
import type { Me } from '@/types/api'
import { useT } from '@/i18n'
import type { MenuEntry } from '@/ui/Menu'
import { Popover } from '@/ui/Popover'
import type { SwitcherApp } from './AppSwitcher'
import { setAssistantOpen, useAssistantOpen } from './assistantState'
import { NotificationList, useUnread } from './Notifications'
import { useAccountEntries } from './UserMenu'

type Settings = { label: string; open: () => void }

export function useBarRest(me: Me, apps: readonly SwitcherApp[], settings?: Settings): { rest: MenuEntry[]; notices: ReactNode } {
  const t = useT()
  const [reading, setReading] = useState(false)
  const { label } = useUnread()
  const account = useAccountEntries(me, settings)
  const hasAssistant = usePage().props.aiEnabled === true
  const assistantOpen = useAssistantOpen()
  const rest: MenuEntry[] = [
    ...(hasAssistant ? [{ id: 'assistant', label: t('shell.ai.open'), icon: SparklesIcon, onSelect: () => setAssistantOpen(!assistantOpen) }] : []),
    { id: 'notifications', label, icon: BellIcon, onSelect: () => setReading(true) },
    { id: 'apps', label: t('app.switcher'), icon: LayoutGridIcon, submenu: apps.filter((one) => !one.locked).map((one) => ({ id: one.id, label: one.label, onSelect: () => router.visit(one.href) })) },
    { kind: 'separator', id: 'sep-account' },
    ...account,
  ]
  const notices = (
    <Popover open={reading} onOpenChange={setReading} align="end" size="panel" padding="none" label={t('shell.notifications')} anchor={<span />}>
      <NotificationList close={() => setReading(false)} />
    </Popover>
  )
  return { rest, notices }
}
