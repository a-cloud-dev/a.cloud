import { DownloadIcon, FolderIcon } from 'lucide-react'
import type { PropsOf } from '@a-cloud/ui/contract'
import { triggerDownload } from '@/http/download'
import { urls } from '@/http/url'
import { useFormat, useT } from '@/i18n'
import { AttachedFiles } from '@/ui/AttachedFiles'
import { Lightbox } from '@/ui/Lightbox'
import type { MenuEntry } from '@/ui/Menu'
import { menuEntries } from './actions.tsx'
import { linkOf } from './linkOf.ts'
import { filesAddress } from './filesAddress.ts'
import { sends, usePageFiles, type PartProps } from './part.ts'
import { fileAddress } from './session.ts'
import { useOpened } from './useOpened.ts'
import { useCopy } from './useCopy.ts'

type Attached = PropsOf<'Attachments'>['files'][number]

export default function RemoteAttachments({ session, node }: PartProps<'Attachments'>) {
  const { files, label, as, menu = [], disabled = false } = node.props
  const t = useT()
  const format = useFormat()
  const addresses = usePageFiles(session)
  const copy = useCopy(session)
  const on = sends(session, node)
  const open = on('open', (id: string) => id)
  const { shown, show, close } = useOpened(node.props.open, open, on('close', () => null))
  const remove = disabled ? undefined : on('remove', (id: string) => id)
  const choose = on('choose', (id: string, file: string) => ({ id, file }))
  const pictures = files.filter((file) => file.picture !== undefined)
  const index = pictures.findIndex((file) => file.id === shown)

  const savesOf = ({ file, name }: Attached) => {
    const address = fileAddress(addresses, file)
    return address === undefined ? undefined : () => triggerDownload(address, name)
  }
  const drawn = (file: Attached) => {
    const { id, name, size, note, node: given, version } = file
    const place = given === undefined ? undefined : filesAddress(Number(given), name)
    const saved = fileAddress(addresses, file.file)
    const isPicture = file.picture !== undefined
    const save = savesOf(file)
    const pressed = isPicture ? () => show(id) : open && (() => open(id))
    const saving: MenuEntry[] = save && (pressed || place) ? [{ id: 'host:download', label: t('files.action.download'), icon: DownloadIcon, onSelect: save }] : []
    const leading: MenuEntry[] = place === undefined ? [] : [{ id: 'host:files', label: t('plugin.file.inFiles'), icon: FolderIcon, onSelect: () => session.follow(place) }]
    const own = menuEntries({ items: menu }, (item) => {
      if (item.copy !== undefined) void copy(item.copy)
      if (item.to === undefined) choose?.(item.id, id)
    }, { link: (to) => linkOf(session, to) })
    return {
      id,
      name,
      type: file.type ?? (isPicture ? 'image/*' : ''),
      about: [size === undefined ? undefined : format.bytes(size), note].filter(Boolean).join(' · '),
      picture: fileAddress(addresses, file.picture),
      preview: given !== undefined && version !== undefined ? urls.thumbnail({ id: Number(given), etag: version }) : undefined,
      href: pressed ? undefined : (place ?? saved),
      saves: place === undefined,
      onPress: pressed,
      onRemove: remove && (() => remove(id)),
      entries: [...leading, ...saving, ...own],
    }
  }

  if (files.length === 0) return null
  return (
    <div className="min-w-0 self-stretch">
      <AttachedFiles label={label} rows={as === 'rows'} files={files.map(drawn)} />
      {index < 0 ? null : <Lightbox label={label ?? session.plugin.name} index={index} pictures={pictures.map((file) => ({ src: fileAddress(addresses, file.picture), alt: file.name, name: file.name, onDownload: savesOf(file) }))} onIndex={(at) => show(pictures[at]?.id ?? '')} onClose={close} />}
    </div>
  )
}
