import { router } from '@inertiajs/react'
import { ArrowLeftIcon, DownloadIcon, EllipsisVerticalIcon, FileIcon, FileTextIcon, HistoryIcon, LockIcon, PresentationIcon, PrinterIcon, SearchIcon, SheetIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { CollabPresence } from '@/features/collab/light'
import { useConnect } from '@/features/connect/light'
import { BarEnd, InstanceMark, SuiteBarControls, TopBar } from '@/features/shell/light'
import { Button, IconButton } from '@/ui/Button'
import { Icon } from '@/ui/Icon'
import { Menu, type MenuEntry } from '@/ui/Menu'
import { StatusChip } from '@/ui/kit'
import { isApplePlatform } from '@/ui/hooks/platform'
import { printPage } from '@/ui/hooks/saveText'
import { useMediaQuery } from '@/ui/hooks/useMediaQuery'
import { triggerDownload } from '@/http/download'
import type { CollabParticipant } from '@/types/api'
import { TitleBlock } from '../shell/TitleBlock'
import type { SaveStatus } from '../port/types'
import type { OfficeEditorProps } from '../pageProps'

type Props = {
  editor: OfficeEditorProps
  status: SaveStatus
  readOnly: boolean
  roster: readonly CollabParticipant[]
  youConnection: string | null
  onPalette: () => void
  onShare: () => void
  onHistory: () => void
  onPresent: () => void
  onBack: () => void
  leaving: boolean
}

function extensionOf(name: string): string {
  const dot = name.lastIndexOf('.')
  return dot > 0 ? name.slice(dot) : ''
}

export function kindMark(kind: OfficeEditorProps['kind']) {
  if (kind === 'spreadsheet') return { icon: SheetIcon, tone: 'text-signal-green' }
  if (kind === 'presentation') return { icon: PresentationIcon, tone: 'text-signal-amber' }
  if (kind === 'pdf') return { icon: FileIcon, tone: 'text-signal-red' }
  return { icon: FileTextIcon, tone: 'text-signal-blue' }
}

const KEEP = { only: ['editor'], preserveScroll: true, preserveState: true }

export function EngineHeader({ editor, status, readOnly, roster, youConnection, onPalette, onShare, onHistory, onPresent, onBack, leaving }: Props) {
  const t = useT()
  const compact = useMediaQuery('(max-width: 899px)')
  const connect = useConnect()
  const entry = editor.file
  const extension = extensionOf(entry.name)
  const parentId = editor.parentId
  const canRename = parentId !== undefined && editor.permission === 'edit'
  const mark = kindMark(editor.kind)
  const suite = connect.file({ id: entry.id, name: entry.name, link: `/office/${entry.id}` })
  const paletteLabel = t('office.header.searchCommands')
  const paletteShortcut = isApplePlatform() ? '⌘K' : 'Ctrl K'
  const mobileEntries: MenuEntry[] = [
    { id: 'search', label: paletteLabel, icon: SearchIcon, onSelect: onPalette },
    { id: 'history', label: t('office.header.history'), icon: HistoryIcon, onSelect: onHistory },
    ...(editor.kind === 'presentation' ? [{ id: 'present', label: t('office.deck.present'), icon: PresentationIcon, onSelect: onPresent }] : []),
  ]
  const moreEntries: MenuEntry[] = [
    ...(compact ? mobileEntries : []),
    { id: 'download', label: t('office.cmd.download'), icon: DownloadIcon, onSelect: () => triggerDownload(`/files/${entry.id}/content?download=1`) },
    { id: 'print', label: t('office.cmd.print'), icon: PrinterIcon, onSelect: printPage },
    ...(suite.length > 0 ? [{ kind: 'separator' as const, id: 'sep-connect' }, ...suite] : []),
  ]
  return (
    <div className="print:hidden">
      <TopBar busy={leaving}>
        <IconButton icon={ArrowLeftIcon} label={t('office.header.back')} onClick={onBack} disabled={leaving} tipAlign="start" />
        {compact ? null : <InstanceMark />}
        <Icon icon={mark.icon} size={18} className={`shrink-0 ${mark.tone}`} />
        <div className="flex min-w-0 flex-1 items-center gap-1.5">
          <TitleBlock
            compact={compact}
            file={{ id: String(entry.id), name: entry.name.slice(0, entry.name.length - extension.length), kind: editor.kind === 'spreadsheet' ? 'sheets' : editor.kind === 'presentation' ? 'slides' : 'docs', starred: entry.isStarred, folder: '' }}
            status={status}
            readOnly={readOnly}
            onRename={canRename ? (name) => router.post(`/files/${entry.id}/relocate`, { parentId, name: `${name}${extension}` }, KEEP) : undefined}
            onToggleStar={() => router.put(`/files/${entry.id}/star`, { isStarred: !entry.isStarred }, KEEP)}
          />
          {readOnly && !compact ? <StatusChip label={t('office.mode.view')} signal="gray" /> : null}
        </div>
        <BarEnd>
          <CollabPresence participants={roster} youConnection={youConnection} compact={compact} />
          {!compact && editor.kind === 'presentation' ? (
            <Button variant="outlined" compact icon={PresentationIcon} aria-label={t('office.deck.present')} onClick={onPresent}>
              {t('office.deck.present')}
            </Button>
          ) : null}
          {compact ? null : (
            <>
              <IconButton icon={SearchIcon} label={`${paletteLabel} (${paletteShortcut})`} onClick={onPalette} />
              <IconButton icon={HistoryIcon} label={t('office.header.history')} onClick={onHistory} />
            </>
          )}
          <Button variant="filled" compact icon={LockIcon} aria-label={compact ? t('office.header.share') : undefined} onClick={onShare}>
            {compact ? null : t('office.header.share')}
          </Button>
          <Menu align="end" trigger={<IconButton icon={EllipsisVerticalIcon} label={t('office.toolbar.more')} />} entries={moreEntries} />
          {compact ? null : <span aria-hidden className="mx-1 h-4 w-px bg-border" />}
          <SuiteBarControls current="files" compact={compact} />
        </BarEnd>
      </TopBar>
    </div>
  )
}
