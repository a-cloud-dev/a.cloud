import type { KeyboardEvent } from 'react'
import { useT } from '@/i18n'
import { ChevronLeftIcon, ChevronRightIcon, DownloadIcon, XIcon } from 'lucide-react'
import { sideways } from './keys'
import { IconButton } from './Button'
import { FullscreenDialog } from './FullscreenDialog'
import { ProgressBar } from './ProgressBar'

export type LightboxPicture = { src?: string; alt: string; name?: string; onDownload?: () => void }

const ON_BLACK = 'text-white! [&_svg]:text-white! hover:bg-white/15!'

type Props = { pictures: readonly LightboxPicture[]; index: number; label: string; onIndex: (index: number) => void; onClose: () => void }

export function Lightbox({ pictures, index, label, onIndex, onClose }: Props) {
  const t = useT()
  const picture = pictures[index]
  if (!picture) return null
  const previous = index > 0 ? index - 1 : null
  const next = index < pictures.length - 1 ? index + 1 : null
  const onKeyDown = (event: KeyboardEvent) => {
    const target = [previous, null, next][sideways(event.key) + 1] ?? null
    if (target === null) return
    event.preventDefault()
    onIndex(target)
  }
  return (
    <FullscreenDialog label={label} onClose={onClose} onKeyDown={onKeyDown}>
      <div className="flex h-14 shrink-0 items-center justify-end gap-1 px-3">
        {picture.name === undefined ? null : <span className="min-w-0 flex-1 truncate pl-1 text-sm">{picture.name}</span>}
        {picture.onDownload ? <IconButton icon={DownloadIcon} label={t('files.action.download')} tip={false} className={ON_BLACK} onClick={picture.onDownload} /> : null}
        <IconButton icon={XIcon} label={t('store.closePicture')} tip={false} className={ON_BLACK} onClick={onClose} />
      </div>
      <div className="relative min-h-0 flex-1">
        {picture.src === undefined ? (
          <ProgressBar label={t('common.loading')} className="absolute inset-0 m-auto w-32" />
        ) : (
          <img className="absolute inset-0 m-auto max-h-[calc(100%-0.75rem)] max-w-[calc(100%-1.5rem)] object-contain md:max-w-[calc(100%-8rem)]" src={picture.src} alt={picture.alt} />
        )}
      </div>
      {previous === null ? null : (
        <div className="absolute top-1/2 left-3 -translate-y-1/2 rounded-full bg-black/60">
          <IconButton icon={ChevronLeftIcon} label={t('store.previousPicture')} tip={false} className={ON_BLACK} onClick={() => onIndex(previous)} />
        </div>
      )}
      {next === null ? null : (
        <div className="absolute top-1/2 right-3 -translate-y-1/2 rounded-full bg-black/60">
          <IconButton icon={ChevronRightIcon} label={t('store.nextPicture')} tip={false} className={ON_BLACK} onClick={() => onIndex(next)} />
        </div>
      )}
    </FullscreenDialog>
  )
}
