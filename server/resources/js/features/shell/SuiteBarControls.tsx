import { usePage } from '@inertiajs/react'
import { useState } from 'react'
import { PanelsTopLeftIcon, PanelRightIcon, SparklesIcon } from 'lucide-react'
import { APPS, pluginSwitcherApps, visibleApps } from '@/apps/registry'
import { AppIcon } from '@/apps/icons'
import { useT } from '@/i18n'
import { IconButton } from '@/ui/Button'
import { Popover } from '@/ui/Popover'
import { cn } from '@/ui/cn'
import { accessStateFor } from '@/ui/useAccess'
import { useAccountTheme } from '@/ui/hooks/theme'
import { useRecordRecent } from '@/ui/hooks/recentItems'
import { APP_SIGNALS, SIGNAL_TEXT } from '@/ui/theme/signal'
import { AppSwitcher, type SwitcherApp } from './AppSwitcher'
import { toggleCompanion, toggleCompanionAi, useCompanionLast, useCompanionTab } from './companionState'
import { Notifications } from './Notifications'
import { UserMenu } from './UserMenu'

export function SuiteBarControls({ current, compact = false }: { current: string; compact?: boolean }) {
  const t = useT()
  const { props } = usePage()
  const me = props.me
  const [workspaceOpen, setWorkspaceOpen] = useState(false)
  const companionTab = useCompanionTab()
  const companionLast = useCompanionLast()
  useAccountTheme(props.preferences?.theme)
  useRecordRecent()
  if (!me) return null
  const isAdmin = me.isAdmin === true
  const apps: SwitcherApp[] = [
    ...visibleApps(isAdmin, props.calls, props.instance?.disabledApps, props.access).map((entry: (typeof APPS)[number]) => {
      const state = accessStateFor(props.access, entry.id)
      return {
        id: entry.id,
        href: entry.home,
        label: t(entry.label),
        locked: state.locked ? (state.zoneLabel ?? state.requiredZone ?? 'VPN') : undefined,
        icon: (
          <span className={cn('inline-flex *:text-inherit', SIGNAL_TEXT[APP_SIGNALS[entry.id] ?? 'indigo'])}>
            <AppIcon app={entry.id} />
          </span>
        ),
      }
    }),
    ...pluginSwitcherApps(props.pluginApps, props.access),
  ]
  const controls = (
    <>
      {props.aiEnabled === true ? (
        <IconButton
          icon={SparklesIcon}
          label={t('shell.ai.open')}
          aria-pressed={companionTab === 'ai'}
          className={companionTab === 'ai' ? 'bg-accent text-primary' : 'text-primary'}
          onClick={() => { toggleCompanionAi(companionTab); setWorkspaceOpen(false) }}
        />
      ) : null}
      <IconButton
        icon={PanelRightIcon}
        label={t('shell.companion.toggle')}
        aria-pressed={companionTab !== null}
        className={companionTab !== null ? 'bg-accent' : undefined}
        onClick={() => { toggleCompanion(companionTab, companionLast); setWorkspaceOpen(false) }}
      />
      <Notifications />
      <AppSwitcher apps={apps} current={current} counts={{ mail: props.badges?.mail ?? 0, chat: props.badges?.chat ?? 0 }} />
      <UserMenu me={me} />
    </>
  )
  if (!compact) return controls
  const label = t('shell.workspaceControls')
  return (
    <Popover
      align="end"
      label={label}
      open={workspaceOpen}
      onOpenChange={setWorkspaceOpen}
      trigger={<IconButton icon={PanelsTopLeftIcon} label={label} />}
    >
      <div className="flex flex-wrap items-center gap-1">{controls}</div>
    </Popover>
  )
}
