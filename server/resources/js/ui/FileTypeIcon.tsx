import { FolderSymlinkIcon } from 'lucide-react'
import { Icon } from './Icon'
import { fileKind, KIND_ICON, KIND_SIGNAL } from './fileKind'
import { SIGNAL_TEXT } from './theme/signal'
import { cn } from './shadcn/utils'

type Props = { mime: string; name: string; isDir: boolean; size?: number; shared?: boolean }

export function FileTypeIcon({ mime, name, isDir, size = 24, shared = false }: Props) {
  const kind = fileKind(mime, name, isDir)
  const icon = isDir && shared ? FolderSymlinkIcon : KIND_ICON[kind]
  return (
    <span className={cn('inline-flex flex-none', SIGNAL_TEXT[KIND_SIGNAL[kind]])}>
      <Icon icon={icon} size={size} tinted />
    </span>
  )
}
