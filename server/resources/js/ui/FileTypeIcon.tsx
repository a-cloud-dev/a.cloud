import { FolderSymlinkIcon } from 'lucide-react'
import { Icon } from './Icon'
import { fileKind, KIND_ICON, KIND_SIGNAL, type FileKind } from './fileKind'
import { SIGNAL_TEXT } from './theme/signal'
import { cn } from './shadcn/utils'

type Props = { mime: string; name: string; isDir: boolean; size?: number; shared?: boolean }

export function KindIcon({ kind, size = 24, shared = false }: { kind: FileKind; size?: number; shared?: boolean }) {
  const icon = kind === 'folder' && shared ? FolderSymlinkIcon : KIND_ICON[kind]
  return (
    <span data-kind={kind} className={cn('inline-flex flex-none', SIGNAL_TEXT[KIND_SIGNAL[kind]])}>
      <Icon icon={icon} size={size} tinted />
    </span>
  )
}

export function FileTypeIcon({ mime, name, isDir, size, shared }: Props) {
  return <KindIcon kind={fileKind(mime, name, isDir)} size={size} shared={shared} />
}
