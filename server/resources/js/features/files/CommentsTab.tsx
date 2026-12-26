import { useReducer } from 'react'
import { Trash2Icon } from 'lucide-react'
import type { FileComment, FileEntry } from '@/types/api'
import { call } from '@/http/client'
import { useFormat, useT } from '@/i18n'
import { Avatar } from '@/ui/Avatar'
import { Button, IconButton } from '@/ui/Button'
import { TextField } from '@/ui/Fields'
import { Skeleton } from '@/ui/Skeleton'
import { notifyError } from '@/ui/dom/snackbar'
import { useAsyncResult } from '@/ui/hooks/useAsyncResult'

type Draft = { revision: number; text: string; busy: boolean }
const merge = (state: Draft, change: Partial<Draft>): Draft => ({ ...state, ...change })

type Loaded = { comments: FileComment[] } | { failed: true } | null

function load(key: string): Promise<Loaded> {
  const id = key.split(':')[0]
  return call<FileComment[]>('get', `/files/${id}/comments`).then(
    (comments) => ({ comments }),
    () => ({ failed: true }),
  )
}

export function CommentsTab({ entry }: { entry: FileEntry }) {
  const t = useT()
  const format = useFormat()
  const [draft, patch] = useReducer(merge, { revision: 0, text: '', busy: false })
  const { revision, text, busy } = draft
  const loaded = useAsyncResult<Loaded>(`${entry.id}:${revision}`, load, null, 0)
  const refresh = () => patch({ revision: revision + 1 })
  const post = () => {
    const body = text.trim()
    if (body === '' || busy) return
    patch({ busy: true })
    call<FileComment>('post', `/files/${entry.id}/comments`, { body })
      .then(() => {
        patch({ text: '', revision: revision + 1 })
      })
      .catch(() => notifyError(t('error.generic')))
      .finally(() => patch({ busy: false }))
  }
  const remove = (comment: FileComment) =>
    void call('delete', `/files/${entry.id}/comments/${comment.id}`)
      .then(refresh)
      .catch(() => notifyError(t('error.generic')))
  return (
    <div className="flex flex-col gap-4">
      {loaded === null ? <Skeleton rows={3} /> : null}
      {loaded && 'failed' in loaded ? <p role="alert" className="text-sm text-muted-foreground">{t('details.comments.failed')}</p> : null}
      {loaded && 'comments' in loaded && loaded.comments.length === 0 ? <p className="text-sm text-muted-foreground">{t('details.comments.none')}</p> : null}
      {loaded && 'comments' in loaded ? (
        <ul className="p-0 flex flex-col gap-3">
          {loaded.comments.map((comment) => (
            <li key={comment.id} className="group flex gap-2">
              <Avatar name={comment.author ?? '?'} id={comment.authorId ?? 0} size={24} />
              <div className="min-w-0 flex-1">
                <p className="flex items-center gap-2 text-xs text-muted-foreground">
                  <span className="truncate font-medium text-foreground">{comment.author ?? t('details.comments.deletedUser')}</span>
                  {format.dateTime(comment.createdAt)}
                </p>
                <p className="text-sm wrap-anywhere whitespace-pre-wrap">{comment.body}</p>
              </div>
              {comment.canDelete ? <IconButton small icon={Trash2Icon} label={t('details.comments.delete')} onClick={() => remove(comment)} /> : null}
            </li>
          ))}
        </ul>
      ) : null}
      <form
        className="flex flex-col gap-2"
        onSubmit={(event) => {
          event.preventDefault()
          post()
        }}
      >
        <TextField label={t('details.comments.label')} value={text} maxLength={4000} onChange={(event) => patch({ text: event.target.value })} />
        <Button type="submit" variant="filled" compact disabled={busy || text.trim() === ''}>
          {t('details.comments.post')}
        </Button>
      </form>
    </div>
  )
}
