import { usePage } from '@inertiajs/react'
import { useLauncher } from '@/apps/launcher'
import { useAccountTheme } from '@/ui/hooks/theme'
import { useRecordRecent } from '@/ui/hooks/recentItems'
import { AppSwitcher } from './AppSwitcher'
import { AssistantButton } from './AssistantButton'
import { Notifications } from './Notifications'
import { UserMenu } from './UserMenu'

export function SuiteBarControls({ current }: { current: string }) {
  const { apps } = useLauncher()
  const { props } = usePage()
  const me = props.me
  useAccountTheme(props.preferences?.theme)
  useRecordRecent()
  if (!me) return null
  return (
    <>
      <AssistantButton />
      <Notifications />
      <AppSwitcher apps={apps} current={current} />
      <UserMenu me={me} />
    </>
  )
}
