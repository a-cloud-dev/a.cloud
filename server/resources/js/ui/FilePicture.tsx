import { useState } from 'react'
import { fileKind } from './fileKind'
import { FileTypeIcon } from './FileTypeIcon'
import { Thumbnail } from './Thumbnail'
import { CoverFrame } from './TileCover'

type Props = { src?: string; name: string; large?: boolean }

export function FilePicture({ src, name, large = false }: Props) {
  const [broken, setBroken] = useState<string>()
  const kind = fileKind('', name, false)
  const isPicture = kind === 'image' || kind === 'video'
  const isShown = src !== undefined && broken !== src && (large || isPicture)
  return (
    <CoverFrame slot="file-picture" large={large} filled={large || isShown}>
      {isShown ? (
        <Thumbnail src={src} loading="lazy" draggable={false} className={isPicture ? undefined : 'object-top'} onError={() => setBroken(src)} />
      ) : (
        <FileTypeIcon mime="" name={name} isDir={false} size={large ? 48 : 20} />
      )}
    </CoverFrame>
  )
}
