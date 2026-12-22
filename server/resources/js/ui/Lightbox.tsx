import type { KeyboardEvent } from 'react'
import { ChevronLeftIcon, ChevronRightIcon, XIcon } from 'lucide-react'
import { IconButton } from './Button'
import { FullscreenDialog } from './FullscreenDialog'

export type LightboxPicture = { src: string; alt: string }

export type LightboxLabels = { title: string; close: string; previous: string; next: string }

const ON_BLACK = 'text-white! [&_svg]:text-white! hover:bg-white/15!'

type Props = { pictures: readonly LightboxPicture[]; index: number; labels: LightboxLabels; onIndex: (index: number) => void; onClose: () => void }

export function Lightbox({ pictures, index, labels, onIndex, onClose }: Props) {
  const picture = pictures[index]
  if (!picture) return null
  const previous = index > 0 ? index - 1 : null
  const next = index < pictures.length - 1 ? index + 1 : null
  const onKeyDown = (event: KeyboardEvent) => {
    const target = event.key === 'ArrowLeft' ? previous : event.key === 'ArrowRight' ? next : null
    if (target === null) return
    event.preventDefault()
    onIndex(target)
  }
  return (
    <FullscreenDialog label={labels.title} onClose={onClose} onKeyDown={onKeyDown}>
      <div className="flex h-14 shrink-0 items-center justify-end px-3">
        <IconButton icon={XIcon} label={labels.close} tip={false} className={ON_BLACK} onClick={onClose} />
      </div>
      <div className="relative min-h-0 flex-1">
        <img className="absolute inset-0 m-auto max-h-[calc(100%-0.75rem)] max-w-[calc(100%-1.5rem)] object-contain md:max-w-[calc(100%-8rem)]" src={picture.src} alt={picture.alt} />
      </div>
      {previous === null ? null : (
        <div className="absolute top-1/2 left-3 -translate-y-1/2 rounded-full bg-black/60">
          <IconButton icon={ChevronLeftIcon} label={labels.previous} tip={false} className={ON_BLACK} onClick={() => onIndex(previous)} />
        </div>
      )}
      {next === null ? null : (
        <div className="absolute top-1/2 right-3 -translate-y-1/2 rounded-full bg-black/60">
          <IconButton icon={ChevronRightIcon} label={labels.next} tip={false} className={ON_BLACK} onClick={() => onIndex(next)} />
        </div>
      )}
    </FullscreenDialog>
  )
}
