import { useState } from 'react'
import { fileKind } from './fileKind'
import { FileTypeIcon } from './FileTypeIcon'
import { Thumbnail } from './Thumbnail'
import { CoverFrame } from './TileCover'

type Props = { src: string; name: string; large?: boolean }

export function FilePicture({ src, name, large = false }: Props) {
  const [broken, setBroken] = useState<string>()
  const kind = fileKind('', name, false)
  return (
    <CoverFrame slot="file-picture" large={large} filled={large || broken !== src}>
      {broken === src ? (
        <FileTypeIcon mime="" name={name} isDir={false} size={large ? 48 : 20} />
      ) : (
        <Thumbnail src={src} loading="lazy" draggable={false} className={kind === 'image' || kind === 'video' ? undefined : 'object-top'} onError={() => setBroken(src)} />
      )}
    </CoverFrame>
  )
}
