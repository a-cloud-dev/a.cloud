import { useState } from 'react'
import { useT } from '@/i18n'
import { InfoIcon } from 'lucide-react'
import type { FileBarStatus } from '@a-cloud/ui/filebar'
import { Button } from '../Button'
import { Icon } from '../Icon'
import { NameField } from '../NameField'
import { PLUGIN_ICON_GLYPHS } from '../pluginIcons'
import { SIGNAL_TEXT } from '../theme/signal'
import { cn } from '../shadcn/utils'
import type { OpenFile } from './state'

type NameProps = { file: OpenFile; title: string; tight: boolean }

const beforeExtension = (name: string): number => {
  const dot = name.lastIndexOf('.')
  return dot > 0 ? dot : name.length
}

export function FileName({ file, title, tight }: NameProps) {
  const t = useT()
  const [naming, setNaming] = useState(false)
  const { rename, pressTitle } = file
  const press = rename ? () => setNaming(true) : pressTitle
  const save = (name: string) => {
    setNaming(false)
    rename?.(name)
  }
  const cancel = () => {
    setNaming(false)
    file.focus()
  }
  return (
    <>
      <h1 data-slot={naming ? undefined : 'header-title'} title={title} className={cn('truncate text-base font-semibold', tight ? 'min-w-0' : 'max-w-lg', naming && 'sr-only')}>
        {press ? (
          <Button variant="name" block onClick={press} title={rename ? `${t('files.rename.label')}: ${title}` : title}>
            <span className="truncate text-base font-semibold">{title}</span>
          </Button>
        ) : (
          title
        )}
      </h1>
      {naming ? (
        <div className={cn('flex min-w-0', tight ? 'flex-1' : 'w-80')}>
          <NameField label={t('files.rename.label')} initial={title} selectTo={beforeExtension(title)} saveLabel={t('common.save')} cancelLabel={t('common.cancel')} onSave={save} onCancel={cancel} />
        </div>
      ) : null}
    </>
  )
}

export function FileStatus({ status, small }: { status?: FileBarStatus; small: boolean }) {
  const icon = status?.icon ? PLUGIN_ICON_GLYPHS[status.icon] : small ? InfoIcon : undefined
  return (
    <div role="status" title={small ? status?.text : undefined} className={cn('flex shrink-0 items-center gap-1 px-1 text-sm', status?.signal ? SIGNAL_TEXT[status.signal] : 'text-muted-foreground')}>
      {status && icon ? <Icon icon={icon} size={16} /> : null}
      <span className={small ? 'sr-only' : undefined}>{status?.text}</span>
    </div>
  )
}
