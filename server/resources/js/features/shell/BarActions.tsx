import { useT } from '@/i18n'
import { IconButton } from '@/ui/Button'
import { useIsPhone } from '@/ui/hooks/useMediaQuery'
import { AssistantButton } from './AssistantButton'
import { CreateMenu } from './CreateMenu'
import { Notifications } from './Notifications'
import { openOverlay } from './overlayState'
import { SearchIcon } from 'lucide-react'

export function BarActions({ create }: { create: boolean }) {
  const t = useT()
  const phone = useIsPhone()
  return (
    <>
      {phone ? <IconButton icon={SearchIcon} label={t('shell.search')} onClick={() => openOverlay('palette')} /> : null}
      {create ? <CreateMenu compact={phone} /> : null}
      <AssistantButton />
      <Notifications />
    </>
  )
}
