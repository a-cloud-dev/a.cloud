import type { ChatRoomDetail } from '@/types/api'
import { moveFocus } from '@/ui/hooks/useHotkeys'
import { RowButton, SearchField } from '@/ui/kit'
import { chatActions } from './actions'
import { timeText } from './clock'
import type { ChatTranslator } from './messages'
import { excerpt, highlightParts, termState, trimTerm } from './model/search'

type Props = { room: ChatRoomDetail; term: string; t: ChatTranslator; onTerm: (term: string) => void; onReveal: (id: string) => void; onClose: () => void }

export function SearchPanel({ room, term, t, onTerm, onReveal, onClose }: Props) {
  const wanted = trimTerm(term)
  const ready = termState(term) === 'ready'
  const submit = () => {
    if (ready) chatActions.search(room.id, wanted)
  }
  const open = (id: string) => {
    onClose()
    chatActions.history(room.id, { around: id }, { onFinish: () => onReveal(id) })
  }
  return (
    <div
      className="flex min-h-0 flex-1 flex-col"
      onKeyDown={(event) => {
        if (event.key === 'Escape') {
          event.preventDefault()
          onClose()
        }
        if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
          event.preventDefault()
          moveFocus('[data-hit]', event.key === 'ArrowDown' ? 1 : -1)
        }
      }}
    >
      <div className="p-3">
        <SearchField label={t('chat.search.placeholder')} placeholder={t('chat.search.placeholder')} value={term} onChange={onTerm} onClear={onClose} clearLabel={t('chat.search.close')} onSubmit={submit} inputProps={{ autoFocus: true }} />
      </div>
      <div className="scroll-thin min-h-0 flex-1 overflow-y-auto px-3 pb-3">
        {!ready ? (
          <p className="px-1 text-sm text-muted-foreground">{t('chat.search.hint')}</p>
        ) : room.hits.length === 0 ? (
          <p className="px-1 text-sm text-muted-foreground" role="status">
            {t('chat.search.none')}
          </p>
        ) : (
          <ul aria-label={t('chat.search.results')} className="flex flex-col">
            {room.hits.map((hit) => (
              <li key={hit.id} className="border-b border-border last:border-b-0">
                <RowButton data-hit className="h-auto flex-col items-start gap-0.5 px-1 py-2" onClick={() => open(hit.id)}>
                  <span className="flex items-baseline gap-2 text-sm">
                    <span className="font-medium">{hit.senderName}</span>
                    <time className="text-xs text-subtle">{timeText(hit.at, t.locale)}</time>
                  </span>
                  <span className="text-base break-words text-muted-foreground">
                    {highlightParts(excerpt(hit.body, wanted), wanted).map((part, index) =>
                      part.hit ? (
                        <mark key={index} className="rounded-sm bg-selected px-0.5 text-selected-foreground">
                          {part.text}
                        </mark>
                      ) : (
                        <span key={index}>{part.text}</span>
                      ),
                    )}
                  </span>
                </RowButton>
              </li>
            ))}
          </ul>
        )}
      </div>
    </div>
  )
}
