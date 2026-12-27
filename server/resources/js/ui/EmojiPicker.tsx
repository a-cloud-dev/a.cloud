import type { ReactElement } from 'react'
import { useT } from '@/i18n'
import { COARSE_QUERY } from './hooks/useMediaQuery'
import { Popover } from './Popover'
import { readyView } from './readyView'

const Grid = readyView(() => import('./emoji/EmojiGrid').then((module) => module.EmojiGrid), <div className="h-66" />)

export const prepareEmoji = Grid.prepare

type Props = { trigger: ReactElement; open: boolean; restoreFocus?: boolean; onOpenChange: (open: boolean) => void; onChoose: (sign: string) => void }

export function EmojiPicker({ trigger, open, restoreFocus, onOpenChange, onChoose }: Props) {
  const t = useT()
  return (
    <Popover focus={window.matchMedia(COARSE_QUERY).matches ? 'panel' : 'move'} label={t('emoji.choose')} size="menu" trigger={trigger} open={open} restoreFocus={restoreFocus} onOpenChange={onOpenChange}>
      <Grid.View onChoose={onChoose} />
    </Popover>
  )
}
