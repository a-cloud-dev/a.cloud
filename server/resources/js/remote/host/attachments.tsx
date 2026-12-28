import { useState } from 'react'
import { DownloadIcon } from 'lucide-react'
import type { PropsOf } from '@a-cloud/ui/contract'
import { triggerDownload } from '@/http/download'
import { useFormat, useT } from '@/i18n'
import { AttachedFiles } from '@/ui/AttachedFiles'
import { Lightbox } from '@/ui/Lightbox'
import type { MenuEntry } from '@/ui/Menu'
import { menuEntries } from './actions.tsx'
import { sends, usePageFiles, type PartProps } from './part.ts'
import { fileAddress } from './session.ts'
import { useCopy } from './useCopy.ts'

type Attached = PropsOf<'Attachments'>['files'][number]

export default function RemoteAttachments({ session, node }: PartProps<'Attachments'>) {
  const { files, label, as, menu = [], disabled = false } = node.props
  const t = useT()
  const format = useFormat()
  const addresses = usePageFiles(session)
  const copy = useCopy(session)
  const [shown, setShown] = useState<string | null>(null)
  const on = sends(session, node)
  const open = on('open', (id: string) => id)
  const remove = disabled ? undefined : on('remove', (id: string) => id)
  const choose = on('choose', (id: string, file: string) => ({ id, file }))
  const pictures = files.filter((file) => file.picture !== undefined)
  const index = pictures.findIndex((file) => file.id === shown)

  const show = (id: string) => {
    setShown(id)
    open?.(id)
  }
  const savesOf = ({ file, name }: Attached) => {
    const address = fileAddress(addresses, file)
    return address === undefined ? undefined : () => triggerDownload(address, name)
  }
  const drawn = (file: Attached) => {
    const { id, name, size, note } = file
    const isPicture = file.picture !== undefined
    const save = savesOf(file)
    const pressed = isPicture ? () => show(id) : open && (() => open(id))
    const saving: MenuEntry[] = save && pressed ? [{ id: 'host:download', label: t('files.action.download'), icon: DownloadIcon, onSelect: save }] : []
    const own = menuEntries({ items: menu }, (item) => {
      if (item.copy !== undefined) void copy(item.copy)
      choose?.(item.id, id)
    })
    return {
      id,
      name,
      type: file.type ?? (isPicture ? 'image/*' : ''),
      about: [size === undefined ? undefined : format.bytes(size), note].filter(Boolean).join(' · '),
      picture: fileAddress(addresses, file.picture),
      href: pressed ? undefined : fileAddress(addresses, file.file),
      onPress: pressed,
      onRemove: remove && (() => remove(id)),
      entries: [...saving, ...own],
    }
  }

  if (files.length === 0) return null
  return (
    <>
      <AttachedFiles label={label} rows={as === 'rows'} files={files.map(drawn)} />
      {index < 0 ? null : <Lightbox label={label ?? session.plugin.name} index={index} pictures={pictures.map((file) => ({ src: fileAddress(addresses, file.picture), alt: file.name, name: file.name, onDownload: savesOf(file) }))} onIndex={(at) => show(pictures[at]?.id ?? '')} onClose={() => setShown(null)} />}
    </>
  )
}
