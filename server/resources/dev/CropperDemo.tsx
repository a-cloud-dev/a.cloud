import { useRef, useState } from 'react'
import { Button } from '@/ui/Button'
import { FilePicker } from '@/ui/FilePicker'
import { ImageCropper, type ImageCropperLabels } from '@/ui/ImageCropper'
import type { Say } from './TreeDemo'

const LABELS: Record<'en' | 'de', ImageCropperLabels> = {
  en: { title: 'Adjust picture', move: 'Drag the picture or move it with the arrow keys', zoom: 'Zoom', cancel: 'Cancel', apply: 'Use picture' },
  de: { title: 'Bild anpassen', move: 'Bild ziehen oder mit den Pfeiltasten verschieben', zoom: 'Zoom', cancel: 'Abbrechen', apply: 'Bild verwenden' },
}

export function CropperDemo({ isGerman, say }: { isGerman: boolean; say: Say }) {
  const input = useRef<HTMLInputElement>(null)
  const [picture, setPicture] = useState<File | null>(null)
  return (
    <div>
      <Button variant="outlined" onClick={() => input.current?.click()}>{isGerman ? 'Bild wählen' : 'Choose a picture'}</Button>
      <FilePicker ref={input} onFiles={(files) => setPicture(files[0] ?? null)} />
      <ImageCropper
        picture={picture}
        shape="square"
        size={256}
        labels={LABELS[isGerman ? 'de' : 'en']}
        onCancel={() => setPicture(null)}
        onDone={(dataUrl) => {
          say('cropped', dataUrl.slice(0, 23))
          setPicture(null)
        }}
        onFailed={() => {
          say('failed', null)
          setPicture(null)
        }}
      />
    </div>
  )
}
