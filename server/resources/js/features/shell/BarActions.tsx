import { useT } from '@/i18n'
import { IconButton } from '@/ui/Button'
import { useIsSmall } from '@/ui/hooks/useMediaQuery'
import { AssistantButton } from './AssistantButton'
import { CreateMenu } from './CreateMenu'
import { Notifications } from './Notifications'
import { openSearch } from './openSearch'
import { SearchIcon } from 'lucide-react'

export function BarActions({ create }: { create: boolean }) {
  const t = useT()
  const small = useIsSmall()
  return (
    <>
      {small ? <IconButton icon={SearchIcon} label={t('shell.search')} onClick={openSearch} /> : null}
      {create && !small ? <CreateMenu /> : null}
      <AssistantButton />
      <Notifications />
    </>
  )
}
