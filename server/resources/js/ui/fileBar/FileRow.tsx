import type { ReactNode } from 'react'
import { useT } from '@/i18n'
import { ArrowLeftIcon } from 'lucide-react'
import { IconButton, IconLink } from '../Button'
import { FILE_TYPE_KIND } from '../fileKind'
import { KindIcon } from '../FileTypeIcon'
import type { MenuEntry } from '../Menu'
import { BarRow } from './BarRow'
import { FileName, FileStatus } from './FileName'
import { useHeading, type OpenFile } from './state'

const ICON_SIZE = 24

type Props = {
  file: OpenFile
  phone: boolean
  field: ReactNode
  lens: ReactNode
  rest: readonly MenuEntry[]
  children: ReactNode
}

export function FileRow({ file, phone, children, ...parts }: Props) {
  const t = useT()
  const { title, status } = useHeading(file.state)
  const { back } = file
  return (
    <BarRow
      of="file"
      target={file}
      start={file.start}
      end={file.end}
      content={`${title}|${status?.text}`}
      more={t('shell.nav.more')}
      phone={phone}
      keepsMain={phone && file.end.some((action) => action.main && action.icon)}
      lead={
        <>
          {back ? back.href === undefined ? <IconButton icon={ArrowLeftIcon} label={back.label} tipAlign="start" onClick={back.go} /> : <IconLink href={back.href} icon={ArrowLeftIcon} label={back.label} /> : null}
          <span className="inline-flex shrink-0 px-1">{typeof file.icon === 'string' ? <KindIcon kind={FILE_TYPE_KIND[file.icon]} size={ICON_SIZE} /> : <img src={file.icon.src} alt="" width={ICON_SIZE} height={ICON_SIZE} className="object-contain" />}</span>
        </>
      }
      name={({ tight, small }) => (
        <>
          <FileName file={file} title={title} tight={tight} />
          <FileStatus status={status} small={small} />
        </>
      )}
      {...parts}
    >
      {children}
    </BarRow>
  )
}
