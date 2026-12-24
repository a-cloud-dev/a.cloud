import { useState } from 'react'
import { router, usePage } from '@inertiajs/react'
import { BellIcon, LayoutGridIcon, SearchIcon, SparklesIcon } from 'lucide-react'
import type { Me } from '@/types/api'
import { useT } from '@/i18n'
import { IconButton } from '@/ui/Button'
import { FileRow } from '@/ui/fileBar/FileRow'
import type { OpenFile } from '@/ui/fileBar/state'
import type { MenuEntry } from '@/ui/Menu'
import { Popover } from '@/ui/Popover'
import { AppSwitcher, type SwitcherApp } from './AppSwitcher'
import { AssistantButton } from './AssistantButton'
import { setAssistantOpen, useAssistantOpen } from './assistantState'
import { SearchButton } from './BarSearch'
import { NotificationList, Notifications, useUnread } from './Notifications'
import { openOverlay } from './overlayState'
import { useAccountEntries, UserMenu } from './UserMenu'

type Props = { file: OpenFile; app: SwitcherApp; apps: readonly SwitcherApp[]; me: Me | null; phone: boolean; settings: (() => void) | null }
type Signed = Omit<Props, 'me'> & { me: Me }

function useFileTexts() {
  const t = useT()
  return { more: t('shell.nav.more'), rename: t('files.rename.label'), save: t('common.save'), cancel: t('common.cancel') }
}

export function FileBar({ me, ...props }: Props) {
  const texts = useFileTexts()
  if (me) return props.phone ? <PhoneBar {...props} me={me} /> : <WideBar {...props} me={me} />
  return <FileRow file={props.file} texts={texts} phone={props.phone} search={() => null} rest={[]}>{null}</FileRow>
}

function Search({ file, small }: { file: OpenFile; small: boolean }) {
  const t = useT()
  const label = file.search?.placeholder ?? t('shell.search.everywhere')
  return small ? <IconButton icon={SearchIcon} label={label} onClick={() => openOverlay('palette')} /> : <SearchButton label={label} />
}

const settingsOf = (label: string, open: (() => void) | null) => (open ? { label, open } : undefined)

function WideBar({ file, app, apps, me, settings }: Signed) {
  const t = useT()
  const texts = useFileTexts()
  return (
    <FileRow file={file} texts={texts} phone={false} search={(small) => <Search file={file} small={small} />} rest={[]}>
      <AssistantButton />
      <Notifications />
      <AppSwitcher apps={apps} current={app.id} />
      <UserMenu me={me} settings={settingsOf(t('app.settingsOf', { app: app.label }), settings)} />
    </FileRow>
  )
}

function PhoneBar({ file, app, apps, me, settings }: Signed) {
  const t = useT()
  const texts = useFileTexts()
  const [reading, setReading] = useState(false)
  const { label } = useUnread()
  const account = useAccountEntries(me, settingsOf(t('app.settingsOf', { app: app.label }), settings))
  const hasAssistant = usePage().props.aiEnabled === true
  const assistantOpen = useAssistantOpen()
  const rest: MenuEntry[] = [
    ...(hasAssistant ? [{ id: 'assistant', label: t('shell.ai.open'), icon: SparklesIcon, onSelect: () => setAssistantOpen(!assistantOpen) }] : []),
    { id: 'notifications', label, icon: BellIcon, onSelect: () => setReading(true) },
    { id: 'apps', label: t('app.switcher'), icon: LayoutGridIcon, submenu: apps.filter((one) => !one.locked).map((one) => ({ id: one.id, label: one.label, onSelect: () => router.visit(one.href) })) },
    { kind: 'separator', id: 'sep-account' },
    ...account,
  ]
  return (
    <FileRow file={file} texts={texts} phone search={(small) => <Search file={file} small={small} />} rest={rest}>
      <Popover open={reading} onOpenChange={setReading} align="end" size="panel" padding="none" label={t('shell.notifications')} anchor={<span />}>
        <NotificationList close={() => setReading(false)} />
      </Popover>
    </FileRow>
  )
}
