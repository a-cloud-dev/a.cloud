import { useState, type ReactNode } from 'react'
import { Button } from '../../Button'
import { Dialog } from '../../Dialog'
import { TextField } from '../../Fields'
import { FileTypeIcon } from '../../FileTypeIcon'
import { useAsyncResult } from '../../hooks/useAsyncResult'
import { RowButton } from '../../kit'
import { useT } from '@/i18n'
import type { FileHit, IssueHit, RichSources } from './hits'

export type Embed = { name: 'fileEmbed' | 'issueEmbed'; attrs: Record<string, string | boolean> }

type Props = { kind: 'file' | 'issue'; sources: Partial<RichSources>; onPick: (embed: Embed) => void; onClose: () => void }

const NO_FILES: readonly FileHit[] = []
const NO_ISSUES: readonly IssueHit[] = []

function Hit({ onPick, children }: { onPick: () => void; children: ReactNode }) {
  return (
    <li>
      <RowButton className="min-h-row gap-3 px-2" onClick={onPick}>
        {children}
      </RowButton>
    </li>
  )
}

export function EmbedDialog({ kind, sources, onPick, onClose }: Props) {
  const t = useT()
  const [query, setQuery] = useState('')
  const text = query.trim() ? query.trim() : null
  const files = useAsyncResult(kind === 'file' ? text : null, async (q) => (await sources.files?.(q)) ?? NO_FILES, NO_FILES)
  const issues = useAsyncResult(kind === 'issue' ? text : null, async (q) => (await sources.issues?.(q)) ?? NO_ISSUES, NO_ISSUES)
  const none = text !== null && files.length === 0 && issues.length === 0
  return (
    <Dialog
      open
      onOpenChange={(open) => (open ? undefined : onClose())}
      title={kind === 'file' ? t('rt.file.title') : t('rt.issue.title')}
      width={520}
      closeLabel={t('rt.cancel')}
      actions={
        <Button variant="text" onClick={onClose}>
          {t('rt.cancel')}
        </Button>
      }
    >
      <div className="grid gap-2 pt-1">
        <TextField label={kind === 'file' ? t('rt.file.search') : t('rt.issue.search')} value={query} autoFocus autoComplete="off" onChange={(event) => setQuery(event.target.value)} />
        <ul aria-label={t('rt.embed.results')} className="scroll-thin m-0 max-h-60 list-none overflow-y-auto p-0">
          {none ? <li className="px-2 py-2 text-sm text-muted-foreground">{t('rt.embed.none')}</li> : null}
          {files.map((file) => (
            <Hit key={file.id} onPick={() => onPick({ name: 'fileEmbed', attrs: { name: file.name, mime: file.mime, href: file.href } })}>
              <FileTypeIcon mime={file.mime} name={file.name} isDir={false} size={18} />
              <span className="min-w-0 flex-1 truncate">{file.name}</span>
              <span className="text-xs text-muted-foreground">{file.place}</span>
            </Hit>
          ))}
          {issues.map((issue) => (
            <Hit key={issue.id} onPick={() => onPick({ name: 'issueEmbed', attrs: { key: issue.key, title: issue.title, resolved: issue.resolved, href: issue.href } })}>
              <span className="text-xs font-medium text-muted-foreground">{issue.key}</span>
              <span className="min-w-0 flex-1 truncate">{issue.title}</span>
              <span className="text-xs text-muted-foreground">{issue.project}</span>
            </Hit>
          ))}
        </ul>
      </div>
    </Dialog>
  )
}
