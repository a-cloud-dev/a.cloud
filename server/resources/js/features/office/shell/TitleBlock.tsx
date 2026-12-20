import { StarIcon } from 'lucide-react'
import { IconButton } from '@/ui/Button'
import { InlineInput } from '@/ui/kit'
import { useT } from '@/i18n'
import type { SaveStatus } from '../port/types'
import { SaveIndicator } from './SaveIndicator'
import type { OfficeFileInfo } from './types'

type Props = {
  file: OfficeFileInfo
  status: SaveStatus
  readOnly: boolean
  compact: boolean
  onRename?: (name: string) => void
  onToggleStar?: () => void
}

export function TitleBlock({ file, status, readOnly, compact, onRename, onToggleStar }: Props) {
  const t = useT()
  const commit = (value: string) => {
    const name = value.trim()
    if (name.length > 0 && name !== file.name) onRename?.(name)
  }
  return (
    <div className="flex h-control min-w-0 items-center gap-1">
      <InlineInput
        key={file.name}
        defaultValue={file.name}
        label={t('office.title.rename')}
        readOnly={readOnly || !onRename}
        variant="plain"
        width={`min(${Math.max(6, Math.min(file.name.length + 2, compact ? 18 : 36))}ch, 100%)`}
        height={28}
        className="font-semibold"
        onBlur={(event) => {
          if (event.target instanceof HTMLInputElement) commit(event.target.value)
        }}
        selectOnFocus
        onKeyDown={(event) => {
          if (event.key === 'Enter' && event.target instanceof HTMLInputElement) event.target.blur()
        }}
      />
      {compact || !onToggleStar ? null : (
        <IconButton
          small
          icon={StarIcon}
          filled={file.starred}
          aria-pressed={file.starred}
          label={file.starred ? t('office.title.unstar') : t('office.title.star')}
          className={file.starred ? 'text-signal-amber hover:text-signal-amber [&_svg]:text-signal-amber' : undefined}
          onClick={onToggleStar}
        />
      )}
      <SaveIndicator status={status} compact={compact} />
    </div>
  )
}
