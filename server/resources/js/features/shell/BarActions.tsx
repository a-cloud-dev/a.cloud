import { useT } from '@/i18n'
import { IconButton } from '@/ui/Button'
import { useIsPhone } from '@/ui/hooks/useMediaQuery'
import { AssistantButton } from './AssistantButton'
import { CreateMenu } from './CreateMenu'
import { Notifications } from './Notifications'
import { openSearch } from './openSearch'
import { SearchIcon } from 'lucide-react'

export function BarActions({ create, lens = false, short = false }: { create: boolean; lens?: boolean; short?: boolean }) {
  const t = useT()
  const phone = useIsPhone()
  return (
    <>
      {lens && phone ? <IconButton icon={SearchIcon} label={t('shell.search')} onClick={openSearch} /> : null}
      {create && !phone ? <CreateMenu short={short} /> : null}
      <AssistantButton />
      <Notifications />
    </>
  )
}
