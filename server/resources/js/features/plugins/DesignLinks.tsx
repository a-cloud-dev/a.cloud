import { useReducer, useState } from 'react'
import { usePage } from '@inertiajs/react'
import { BookOpenIcon, CopyIcon, ExternalLinkIcon, LinkIcon, SearchIcon, SquareCheckBigIcon } from 'lucide-react'
import type { SearchAnswer, SearchHit } from '@/types/api'
import { startIn } from '@/features/connect/light'
import { call } from '@/http/client'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Dialog } from '@/ui/Dialog'
import { Icon } from '@/ui/Icon'
import { InlineInput, RowButton } from '@/ui/kit'
import { absoluteUrl } from '@/ui/hooks/absoluteUrl'
import { copyText } from '@/ui/hooks/clipboard'
import { notify, notifyError } from '@/ui/hooks/snackbar'
import { useAsyncResult } from '@/ui/hooks/useAsyncResult'
import {
  designDestinationAvailable, designDestinationSearch, designIssueComment, designIssueHref,
  designLinkPath, designTargets, designWikiEditor, type DesignDestination,
} from './designLinks'

type File = { id: number }
type Results = { query: string; hits: readonly SearchHit[]; failed?: boolean }
type Props = { file: File; dirty: boolean; onDone: () => void }
type LinkState = { kind: DesignDestination | null; selected: SearchHit | null; posted: boolean; busy: boolean }

function mergeLinkState(state: LinkState, change: Partial<LinkState>): LinkState {
  return { ...state, ...change }
}

function DestinationPicker({ kind, busy, onSelect }: { kind: DesignDestination; busy: boolean; onSelect: (hit: SearchHit) => void }) {
  const t = useT()
  const [query, setQuery] = useState('')
  const text = query.trim()
  const results = useAsyncResult<Results | null>(text.length >= 2 ? text : null, async (key, signal) => {
    try {
      const answer = await call<SearchAnswer>('get', designDestinationSearch(kind, key), undefined, signal)
      return { query: key, hits: designTargets(answer, kind) }
    } catch {
      return { query: key, hits: [], failed: true }
    }
  }, null)
  const prompt = t(kind === 'wiki' ? 'connect.design.wiki.search' : 'connect.design.issue.search')
  return (
    <div className="grid gap-2">
      <InlineInput label={prompt} placeholder={prompt} value={query} disabled={busy} onChange={(event) => setQuery(event.target.value)} />
      {text.length >= 2 && results?.query !== text ? <p role="status" className="text-sm text-muted-foreground">{t('connect.design.searching')}</p> : null}
      {results?.query === text ? (
        <div className="grid max-h-60 gap-1 overflow-y-auto">
          {results.failed ? <p role="alert" className="text-sm text-muted-foreground">{t('connect.design.searchFailed')}</p> : null}
          {!results.failed && results.hits.length === 0 ? <p className="text-sm text-muted-foreground">{t('connect.design.noTargets')}</p> : null}
          {results.hits.map((hit) => (
            <RowButton key={hit.id} disabled={busy} onClick={() => onSelect(hit)} className="min-w-0">
              <Icon icon={kind === 'wiki' ? BookOpenIcon : SquareCheckBigIcon} size={16} />
              <span className="min-w-0 flex-1 truncate text-left">{hit.title}</span>
              <span className="truncate text-xs text-muted-foreground">{hit.container || hit.path}</span>
            </RowButton>
          ))}
        </div>
      ) : null}
    </div>
  )
}

function DesignLinksDialog({ file, dirty, onDone }: Props) {
  const t = useT()
  const { props } = usePage()
  const [{ kind, selected, posted, busy }, patch] = useReducer(mergeLinkState, { kind: null, selected: null, posted: false, busy: false })
  const link = absoluteUrl(designLinkPath(file.id))
  const disabled = props.instance?.disabledApps ?? []
  const wiki = designDestinationAvailable('wiki', disabled, props.access)
  const projects = designDestinationAvailable('issue', disabled, props.access)

  const choose = (next: DesignDestination) => {
    patch({ kind: next, selected: null, posted: false })
  }
  const copy = async () => {
    if (await copyText(link)) notify(t('connect.design.copied'))
    else notifyError(t('connect.design.copyFailed'))
  }
  const newIssue = () => {
    if (dirty || !projects) return
    startIn('projects', { summary: t('connect.design.issue.summary'), description: link })
    onDone()
  }
  const postIssue = async () => {
    if (!selected || !projects || busy || posted) return
    patch({ busy: true })
    try {
      await call('post', `/projects/issue/${selected.id}/comments`, designIssueComment(file.id, new URL(link).origin, t('connect.design.linkLabel')))
      patch({ posted: true })
      notify(t('connect.design.posted'))
    } catch {
      notifyError(t('connect.design.postFailed'))
    } finally {
      patch({ busy: false })
    }
  }
  const issueHref = selected && posted ? designIssueHref(selected) : undefined

  return (
    <Dialog open onOpenChange={(open) => { if (!open && !busy) onDone() }} title={t('connect.design.title')} description={t('connect.design.permissionNote')}>
      <div className="grid gap-4">
        <div className="flex items-center gap-2">
          <InlineInput label={t('connect.design.linkLabel')} value={link} readOnly selectOnFocus className="min-w-0 flex-1" />
          <Button compact variant="outlined" icon={CopyIcon} onClick={() => void copy()}>{t('connect.design.copy')}</Button>
        </div>
        {wiki || projects ? (
          <div className="flex flex-wrap gap-2">
            {wiki ? <Button compact variant={kind === 'wiki' ? 'tonal' : 'outlined'} icon={BookOpenIcon} disabled={busy} onClick={() => choose('wiki')}>{t('connect.design.wiki')}</Button> : null}
            {projects ? <Button compact variant={kind === 'issue' ? 'tonal' : 'outlined'} icon={SearchIcon} disabled={busy} onClick={() => choose('issue')}>{t('connect.design.issue')}</Button> : null}
            {projects ? <Button compact variant="outlined" icon={SquareCheckBigIcon} disabled={busy || dirty} onClick={newIssue}>{t('connect.design.issue.new')}</Button> : null}
          </div>
        ) : null}
        {projects && dirty ? <p className="text-xs text-muted-foreground">{t('connect.design.saveFirst')}</p> : null}
        {kind && (kind === 'wiki' ? wiki : projects) ? <DestinationPicker key={kind} kind={kind} busy={busy} onSelect={(hit) => patch({ selected: hit, posted: false })} /> : null}
        {selected ? (
          <div className="grid gap-2 border-t border-border pt-3">
            <p className="truncate text-sm font-medium">{selected.title}</p>
            {kind === 'wiki' && wiki ? (
              <>
                <p className="text-sm text-muted-foreground">{t('connect.design.wiki.help')}</p>
                <div><Button compact variant="filled" icon={ExternalLinkIcon} href={designWikiEditor(selected.id, file.id)} target="_blank">{t('connect.design.wiki.open')}</Button></div>
              </>
            ) : null}
            {kind === 'issue' && projects ? (
              <div>
                {issueHref ? <Button compact variant="outlined" icon={ExternalLinkIcon} href={issueHref} target="_blank">{t('connect.design.issue.open')}</Button> : null}
                {!posted ? <Button compact variant="filled" icon={LinkIcon} disabled={busy} onClick={() => void postIssue()}>{t('connect.design.issue.post')}</Button> : null}
              </div>
            ) : null}
          </div>
        ) : null}
      </div>
    </Dialog>
  )
}

export function DesignLinks({ file, dirty }: { file: File; dirty: boolean }) {
  const t = useT()
  const [open, setOpen] = useState(false)
  return (
    <>
      <Button variant="outlined" compact icon={LinkIcon} aria-label={t('connect.design.title')} onClick={() => setOpen(true)}>
        <span className="sr-only sm:not-sr-only">{t('connect.design.title')}</span>
      </Button>
      {open ? <DesignLinksDialog file={file} dirty={dirty} onDone={() => setOpen(false)} /> : null}
    </>
  )
}
