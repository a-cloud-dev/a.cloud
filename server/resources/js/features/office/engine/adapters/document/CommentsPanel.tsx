import { useReducer, useSyncExternalStore } from 'react'
import { XIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { Button, IconButton } from '@/ui/Button'
import { Drawer } from '@/ui/Drawer'
import { TextareaField } from '@/ui/Fields'
import { ResizablePane } from '@/ui/ResizablePane'
import type { AdapterContext } from '@/ui/editor/adapter'
import { isApplePlatform } from '@/ui/hooks/platform'
import { useNarrow } from '@/ui/editor/chrome/SidePanel'
import { useEngineQuery } from '@/ui/hooks/useEngineQuery'
import { recordOf } from '@/ui/editor/model/formatState'

type Comment = { id: number; text: string; author: string }

export function readComments(value: unknown): Comment[] {
  return Array.isArray(value) ? value.flatMap((entry) => {
    const { id, text, author } = recordOf(entry)
    return typeof id === 'number' && typeof text === 'string'
      ? [{ id, text, author: typeof author === 'string' ? author : '' }]
      : []
  }) : []
}

type Listing = { kind: 'loading' } | { kind: 'ready'; comments: Comment[] } | { kind: 'failed' }
type State = { text: string; write: 'idle' | 'posting' | 'failed'; listing: Listing }

function update(state: State, patch: Partial<State>): State {
  return { ...state, ...patch }
}

export function CommentsPanel({ session, readOnly, collab, panel, setPanel, onClose }: AdapterContext & { onClose: () => void }) {
  const t = useT()
  const narrow = useNarrow()
  const view = useSyncExternalStore(session.subscribe, session.view, session.view)
  const { revision } = useSyncExternalStore(session.subscribe, session.state, session.state)
  const [{ text, write, listing }, patch] = useReducer(update, { text: '', write: 'idle', listing: { kind: 'loading' } })
  const writable = !readOnly && !collab
  const composing = writable && panel === 'comments-compose'
  const apple = isApplePlatform()
  const canWrite = writable && write !== 'posting' && view.selection.length > 0
  useEngineQuery(session, 'review.comments', revision, (result) => {
    patch({ listing: Array.isArray(result) ? { kind: 'ready', comments: readComments(result) } : { kind: 'failed' } })
  })
  const submit = async () => {
    if (!canWrite || !text.trim()) return
    patch({ write: 'posting' })
    try {
      await session.settled()
      if (session.view().selection.length === 0 || !await session.run('review.newComment', { text: text.trim() })) {
        patch({ write: 'failed' })
        return
      }
      patch({ text: '', write: 'idle' })
      setPanel?.('comments')
    } catch {
      patch({ write: 'failed' })
    }
  }
  const title = t('editor.comments.title')
  const body = (
    <div className="flex flex-col gap-3">
      <div className="flex items-center justify-between">
        <h2 className="text-base font-semibold">{title}</h2>
        {!narrow ? <IconButton small icon={XIcon} label={t('editor.find.close')} onClick={onClose} /> : null}
      </div>
      {composing ? (
        <form className="flex flex-col gap-2" onSubmit={(event) => { event.preventDefault(); void submit() }}>
          <TextareaField
            label={t('editor.comments.compose')}
            helper={t(apple ? 'editor.comments.postMac' : 'editor.comments.postCtrl')}
            rows={3}
            maxLength={4000}
            autoFocus={canWrite}
            value={text}
            disabled={!canWrite}
            onChange={(event) => patch({ text: event.target.value })}
            onKeyDown={(event) => {
              const mod = apple ? event.metaKey && !event.ctrlKey : event.ctrlKey && !event.metaKey
              if (!mod || event.altKey || event.shiftKey || event.key !== 'Enter' || event.nativeEvent.isComposing || event.nativeEvent.keyCode === 229) return
              event.preventDefault()
              if (!event.repeat) void submit()
            }}
          />
          {view.selection.length === 0 ? <p className="text-sm text-muted-foreground">{t('editor.comments.select')}</p> : null}
          <div className="flex justify-end gap-2">
            <Button type="button" variant="outlined" compact disabled={write === 'posting'} onClick={() => { patch({ text: '', write: 'idle' }); setPanel?.('comments') }}>{t('editor.comments.cancel')}</Button>
            <Button type="submit" variant="filled" compact disabled={!canWrite || !text.trim()}>{t('editor.comments.post')}</Button>
          </div>
        </form>
      ) : writable ? (
        <Button type="button" variant="outlined" compact onClick={() => setPanel?.('comments-compose')}>{t('editor.cmd.review.newComment')}</Button>
      ) : <p className="text-sm text-muted-foreground">{t('editor.comments.readOnly')}</p>}
      {listing.kind === 'failed' || write === 'failed' ? <p role="alert" className="text-sm text-muted-foreground">{t('editor.comments.error')}</p> : null}
      {listing.kind === 'loading' ? <p role="status" className="text-sm text-muted-foreground">{t('editor.comments.loading')}</p> : null}
      {listing.kind === 'ready' && listing.comments.length === 0 ? <p className="text-sm text-muted-foreground">{t('editor.comments.empty')}</p> : null}
      <ul className="divide-y divide-border" aria-label={title}>
        {listing.kind === 'ready' && listing.comments.map(({ id, author, text: message }) => (
          <li key={id} className="py-2">
            {author ? <p className="text-sm font-semibold [overflow-wrap:anywhere]">{author}</p> : null}
            <p className="text-sm whitespace-pre-wrap [overflow-wrap:anywhere]">{message}</p>
          </li>
        ))}
      </ul>
    </div>
  )
  if (narrow) return <Drawer open onOpenChange={(open) => { if (!open) onClose() }} title={title} side="right">{body}</Drawer>
  return (
    <ResizablePane storageKey="word-comments" side="right" defaultWidth={304} minWidth={256} maxWidth={440} aria-label={title} className="overflow-y-auto border-l border-border bg-background p-3" onKeyDown={(event) => { if (event.key === 'Escape') onClose() }}>
      {body}
    </ResizablePane>
  )
}
