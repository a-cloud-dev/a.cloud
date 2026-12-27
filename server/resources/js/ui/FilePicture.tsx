import { useState } from 'react'
import { fileKind } from './fileKind'
import { FileTypeIcon } from './FileTypeIcon'
import { cn } from './shadcn/utils'
import { Thumbnail } from './Thumbnail'

type Props = { src: string; name: string; large?: boolean }

export function FilePicture({ src, name, large = false }: Props) {
  const [broken, setBroken] = useState<string>()
  const kind = fileKind('', name, false)
  return (
    <span data-slot="file-picture" className={cn('grid shrink-0 place-items-center overflow-hidden', large ? 'aspect-4/3 w-full border-b border-border' : 'h-6 w-8 rounded-sm', (large || broken !== src) && 'bg-muted')}>
      {broken === src ? (
        <FileTypeIcon mime="" name={name} isDir={false} size={large ? 48 : 20} />
      ) : (
        <Thumbnail src={src} loading="lazy" draggable={false} className={kind === 'image' || kind === 'video' ? undefined : 'object-top'} onError={() => setBroken(src)} />
      )}
    </span>
  )
}
