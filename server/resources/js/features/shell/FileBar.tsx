import { SearchIcon } from 'lucide-react'
import type { Me } from '@/types/api'
import { useT } from '@/i18n'
import { IconButton } from '@/ui/Button'
import { FileRow } from '@/ui/fileBar/FileRow'
import type { OpenFile } from '@/ui/fileBar/state'
import { AppSwitcher, type SwitcherApp } from './AppSwitcher'
import { AssistantButton } from './AssistantButton'
import { useBarRest } from './barRest'
import { SearchButton } from './BarSearch'
import { Notifications } from './Notifications'
import { openOverlay } from './overlayState'
import { UserMenu } from './UserMenu'

type Props = { file: OpenFile; app: SwitcherApp; apps: readonly SwitcherApp[]; me: Me | null; phone: boolean; settings: (() => void) | null }
type Signed = Omit<Props, 'me'> & { me: Me }

function useFileTexts() {
  const t = useT()
  return { more: t('shell.nav.more'), rename: t('files.rename.label'), save: t('common.save'), cancel: t('common.cancel') }
}

export function FileBar({ me, ...props }: Props) {
  const texts = useFileTexts()
  if (me) return props.phone ? <PhoneBar {...props} me={me} /> : <WideBar {...props} me={me} />
  return <FileRow file={props.file} texts={texts} phone={props.phone} field={null} lens={null} rest={[]}>{null}</FileRow>
}

function useSearch(file: OpenFile) {
  const t = useT()
  const label = file.search?.placeholder ?? t('shell.search.everywhere')
  return { field: <SearchButton label={label} />, lens: <IconButton icon={SearchIcon} label={label} onClick={() => openOverlay('palette')} /> }
}

const settingsOf = (label: string, open: (() => void) | null) => (open ? { label, open } : undefined)

function WideBar({ file, app, apps, me, settings }: Signed) {
  const t = useT()
  const texts = useFileTexts()
  return (
    <FileRow file={file} texts={texts} phone={false} {...useSearch(file)} rest={[]}>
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
  const { rest, notices } = useBarRest(me, apps, settingsOf(t('app.settingsOf', { app: app.label }), settings))
  return (
    <FileRow file={file} texts={texts} phone {...useSearch(file)} rest={rest}>
      {notices}
    </FileRow>
  )
}
