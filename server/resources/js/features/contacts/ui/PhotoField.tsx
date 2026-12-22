import { useRef, useState } from 'react'
import { notifyError } from '@/ui/hooks/snackbar'
import { Frame } from '@/ui/Box'
import { FilePicker } from '@/ui/FilePicker'
import { IconButton } from '@/ui/Button'
import { Icon } from '@/ui/Icon'
import { ImageCropper } from '@/ui/ImageCropper'
import { Menu } from '@/ui/Menu'
import { useContactsT } from '../messages'
import { ContactAvatar } from './ContactAvatar'
import { CameraIcon, FileUpIcon, Trash2Icon } from 'lucide-react'

const TYPES = ['image/jpeg', 'image/png', 'image/gif', 'image/webp']

type Props = { name: string; existing: { book: string; uid: string; etag: string } | null; photo: string | null | undefined; onChange: (photo: string | null) => void }

export function PhotoField({ name, existing, photo, onChange }: Props) {
  const t = useContactsT()
  const input = useRef<HTMLInputElement>(null)
  const [picked, setPicked] = useState<File | null>(null)
  const shown = photo === undefined ? existing : null
  const has = photo === undefined ? existing !== null : photo !== null
  const choose = (files: FileList) => {
    const file = files[0]
    if (!file) return
    if (TYPES.includes(file.type)) setPicked(file)
    else notifyError(t('con.photo.type'))
  }
  return (
    <div className="relative size-16 shrink-0">
      <ContactAvatar name={name} size={64} photo={shown} src={typeof photo === 'string' ? photo : null} />
      <Frame className="absolute -right-1 -bottom-1">
        <Menu
          align="end"
          trigger={<IconButton small icon={CameraIcon} label={t('con.photo.change')} />}
          entries={[
            { id: 'upload', label: has ? t('con.photo.replace') : t('con.photo.add'), icon: <Icon icon={FileUpIcon} size={16} />, onSelect: () => input.current?.click() },
            ...(has ? [{ id: 'remove', label: t('con.photo.remove'), icon: <Icon icon={Trash2Icon} size={16} />, onSelect: () => onChange(null) }] : []),
          ]}
        />
      </Frame>
      <FilePicker ref={input} onFiles={(files) => choose(files)} />
      <ImageCropper
        picture={picked}
        labels={{ title: t('con.photo.crop'), move: t('con.photo.cropHint'), zoom: t('con.photo.zoom'), cancel: t('con.cancel'), apply: t('con.photo.apply') }}
        onCancel={() => setPicked(null)}
        onDone={(url) => {
          setPicked(null)
          onChange(url)
        }}
        onFailed={() => notifyError(t('con.photo.failed'))}
      />
    </div>
  )
}
