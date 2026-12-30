import { EllipsisVerticalIcon, XIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { IconButton } from './Button'
import { fileKind } from './fileKind'
import { FilePicture } from './FilePicture'
import { KindIcon } from './FileTypeIcon'
import { Item, List } from './List'
import { Menu, type MenuEntry } from './Menu'
import { Tile } from './Tile'
import { CoverFrame, CoverPicture } from './TileCover'
import { TileList } from './TileList'

type AttachedFile = { id: string; name: string; type: string; about: string; picture?: string; preview?: string; href?: string; saves?: boolean; onPress?: () => void; onRemove?: () => void; entries: readonly MenuEntry[] }

type Props = { files: readonly AttachedFile[]; label?: string; rows?: boolean }

function Sign({ file: { type, name, picture, preview }, large = false }: { file: AttachedFile; large?: boolean }) {
  if (picture !== undefined) return <CoverPicture src={picture} large={large} />
  if (preview !== undefined) return <FilePicture src={preview} name={name} large={large} />
  return (
    <CoverFrame slot="cover-kind" large={large}>
      <KindIcon kind={fileKind(type, name, false)} size={large ? 40 : 20} />
    </CoverFrame>
  )
}

function FileButton({ file: { name, entries, onRemove } }: { file: AttachedFile }) {
  const t = useT()
  if (entries.length === 0) return onRemove ? <IconButton small icon={XIcon} label={t('plugin.upload.remove', { name })} onClick={onRemove} /> : null
  const removing: MenuEntry[] = onRemove ? [{ kind: 'separator', id: 'host:separator' }, { id: 'host:remove', label: t('store.keys.remove'), icon: XIcon, danger: true, onSelect: onRemove }] : []
  return <Menu align="end" trigger={<IconButton small tip={false} icon={EllipsisVerticalIcon} label={t('plugin.row.actions', { title: name })} />} entries={[...entries, ...removing]} />
}

const hasButton = ({ entries, onRemove }: AttachedFile) => entries.length > 0 || onRemove !== undefined

const pressOf = ({ href, saves, onPress }: AttachedFile) => (href === undefined ? { onClick: onPress } : { href, download: saves })

export function AttachedFiles({ files, label, rows = false }: Props) {
  if (rows) {
    return (
      <List label={label}>
        {files.map((file) => (
          <Item key={file.id} leading={<Sign file={file} />} title={file.name} meta={file.about} oneLine trailing={hasButton(file) ? <FileButton file={file} /> : undefined} {...pressOf(file)} />
        ))}
      </List>
    )
  }
  return (
    <TileList label={label}>
      {files.map((file) => (
        <li key={file.id} data-slot="attached-file" title={file.name} className="relative grid min-w-0">
          <Tile flush title={file.name} description={file.about} trailing={hasButton(file) ? <span className="size-control shrink-0" /> : undefined} {...pressOf(file)}>
            <Sign file={file} large />
          </Tile>
          {hasButton(file) ? (
            <span className="absolute right-2 bottom-3">
              <FileButton file={file} />
            </span>
          ) : null}
        </li>
      ))}
    </TileList>
  )
}
