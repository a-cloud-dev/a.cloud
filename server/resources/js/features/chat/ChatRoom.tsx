import { Suspense, lazy, useReducer, useRef } from 'react'
import { LockIcon } from 'lucide-react'
import type { ChatMessage, ChatPerson, ChatRoomDetail } from '@/types/api'
import { chatApi } from '@/http/chat'
import { CopyField } from '@/ui/CopyField'
import { Empty } from '@/ui/Empty'
import { ArrowLeftIcon } from 'lucide-react'
import { Button, IconButton } from '@/ui/Button'
import { cn } from '@/ui/cn'
import { notify } from '@/ui/hooks/snackbar'
import { useLoadOnChange } from '@/ui/hooks/useLoadOnChange'
import { useWhenVisible } from '@/ui/hooks/useWhenVisible'
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/ui/PanelTabs'
import { ResizablePane } from '@/ui/ResizablePane'
import { chatActions } from './actions'
import { ChatHeader } from './ChatHeader'
import { Composer } from './Composer'
import { ChatContext, type MessageContext } from './context'
import type { ChatTranslator } from './messages'

const ChatCall = lazy(() => import('./ChatCall').then((m) => ({ default: m.ChatCall })))
const DetailsPanel = lazy(() => import('./DetailsPanel').then((m) => ({ default: m.DetailsPanel })))
const SaveToFiles = lazy(() => import('./SaveToFiles').then((m) => ({ default: m.SaveToFiles })))
const SearchPanel = lazy(() => import('./SearchPanel').then((m) => ({ default: m.SearchPanel })))
const SettingsPanel = lazy(() => import('./SettingsPanel').then((m) => ({ default: m.SettingsPanel })))
import { NARROW_START, ROOM_START, roomReducer } from './model/roomState'
import { targetIn } from './model/target'
import { ThreadPanel } from './ThreadPanel'
import { Timeline } from './Timeline'

type Props = {
  room: ChatRoomDetail
  narrow: boolean
  calls: boolean
  unread: number
  invited: boolean
  people: ChatPerson[]
  t: ChatTranslator
  draft?: { text: string; nonce: number } | null
  autoCall?: { video: boolean; nonce: number } | null
  onAutoCallDone?: () => void
}

export function ChatRoom({ room, narrow, calls, unread, invited, people, t, draft = null, autoCall = null, onAutoCallDone }: Props) {
  const [{ target, call, panel, search, saving, reveal }, dispatch] = useReducer(roomReducer, narrow ? NARROW_START : ROOM_START)
  const last = room.messages[room.messages.length - 1]
  const hidden = room.encrypted || (call !== null && narrow)
  const seen = useRef('')
  const read = (eventId: string) => {
    seen.current = eventId
    if (unread > 0) chatActions.read(room.id, { eventId })
  }
  useWhenVisible(unread > 0 && last !== undefined, last?.id ?? '', () => (last && (hidden || seen.current === last.id) ? read(last.id) : undefined))
  const contextFor = (scope: string | null): MessageContext => ({
    t,
    roomId: room.id,
    members: room.members,
    canSend: room.canSend && !room.encrypted,
    threadRoot: scope,
    onReply: (message: ChatMessage) => dispatch({ type: 'target', target: { mode: 'reply', message, scope } }),
    onSave: (message: ChatMessage) => dispatch({ type: 'saving', message }),
    onEdit: (message: ChatMessage) => dispatch({ type: 'target', target: { mode: 'edit', message, scope } }),
  })
  const start = (video: boolean) => {
    chatApi
      .join(room.id)
      .then((join) => dispatch({ type: 'call', call: { join, video } }))
      .catch(() => notify(t('chat.call.joinFailed'), { tone: 'error', action: { label: t('chat.retry'), run: () => start(video) } }))
  }
  useLoadOnChange(autoCall ? `${room.id}:${autoCall.nonce}` : 'idle', () => {
    if (!autoCall || !calls || invited || room.encrypted) return
    onAutoCallDone?.()
    start(autoCall.video)
  })
  const switchTab = (value: string) => {
    if (value === 'search') return
    if (value !== 'details' && value !== 'settings') return
    dispatch({ type: 'search', term: null })
    if (room.thread) chatActions.openThread(room.id, null)
    dispatch({ type: 'panel', panel: value })
  }
  const closeSearch = () => {
    dispatch({ type: 'search', term: null })
    chatActions.openThread(room.id, null)
  }
  const closeSide = () => (search !== null ? closeSearch() : room.thread ? chatActions.openThread(room.id, null) : dispatch({ type: 'panel', panel: 'closed' }))
  const clear = () => dispatch({ type: 'target', target: null })
  const main = targetIn(target, null)
  const body = invited ? (
    <Empty layout="fill"
      icon={LockIcon}
      title={room.name}
      body={t('chat.invitedAs')}
      action={
        <div className="flex gap-2">
          <Button variant="filled" onClick={() => chatActions.join(room.id)}>
            {t('chat.join')}
          </Button>
          <Button variant="text" onClick={() => chatActions.leave(room.id)}>
            {t('chat.decline')}
          </Button>
        </div>
      }
    />
  ) : room.encrypted ? (
    <Empty
      icon={LockIcon}
      title={t('chat.encrypted.title')}
      layout="fill"
      body={t('chat.encrypted.lead')}
      action={<CopyField label={t('chat.roomId')} value={room.id} copyLabel={t('chat.copyRoomId')} copiedLabel={t('chat.copiedRoomId')} failedLabel={t('chat.failedAction')} />}
    />
  ) : call ? (
    <Suspense fallback={null}>
      <ChatCall join={call.join} video={call.video} t={t} onLeft={() => {
          chatApi.leave(room.id, call.join.identity).catch(() => undefined)
          dispatch({ type: 'call', call: null })
        }} />
    </Suspense>
  ) : (
    <Timeline room={room} reveal={reveal} onRead={read} />
  )
  const showComposer = !invited && !room.encrypted && !call
  const side = invited ? null : call && narrow ? null : call ? (
    <ResizablePane storageKey="chat-call-side" side="right" defaultWidth={280} minWidth={240} maxWidth={480} aria-label={t('chat.call.chat')} className="border-l border-border">
      <h3 className="flex h-toolbar shrink-0 items-center border-b border-border px-4 text-sm font-semibold">{t('chat.call.chat')}</h3>
      <Timeline room={room} reveal={reveal} onRead={read} />
      <Composer key={main?.message.id ?? 'call'} roomId={room.id} roomName={room.name} members={room.members} t={t} disabled={!room.canSend} reply={main?.mode === 'reply' ? main.message : null} edit={main?.mode === 'edit' ? main.message : null} onClearReply={clear} onClearEdit={clear} />
    </ResizablePane>
  ) : room.thread || search !== null || panel !== 'closed' ? (
    <ResizablePane storageKey="chat-side" side="right" defaultWidth={280} minWidth={240} maxWidth={520} disabled={narrow} className={cn('border-border', narrow ? 'min-w-0 flex-1' : 'border-l')}>
      <Tabs value={room.thread ? 'thread' : search !== null ? 'search' : panel} onValueChange={(value) => switchTab(value)} className="min-h-0 flex-1 gap-0">
        <TabsList className="h-toolbar shrink-0 items-center border-b border-border px-2">
          {narrow ? <IconButton icon={ArrowLeftIcon} label={t('chat.backPanel')} onClick={closeSide} /> : null}
          {room.thread ? <TabsTrigger value="thread">{t('chat.threadTitle')}</TabsTrigger> : null}
          {search !== null ? <TabsTrigger value="search">{t('chat.search.tab')}</TabsTrigger> : null}
          <TabsTrigger value="details">{t('chat.details')}</TabsTrigger>
          <TabsTrigger value="settings">{t('chat.settings')}</TabsTrigger>
        </TabsList>
        {room.thread ? (
          <TabsContent value="thread" className="flex min-h-0 flex-1 flex-col data-[state=inactive]:hidden">
            <ThreadPanel thread={room.thread} roomName={room.name} context={contextFor(room.thread.root.id)} target={targetIn(target, room.thread.root.id)} onClear={clear} />
          </TabsContent>
        ) : null}
        {search !== null ? (
          <TabsContent value="search" className="flex min-h-0 flex-1 flex-col data-[state=inactive]:hidden">
            <Suspense fallback={null}>
              <SearchPanel room={room} term={search} t={t} onTerm={(term) => dispatch({ type: 'search', term })} onReveal={(key) => dispatch({ type: 'reveal', key })} onClose={closeSearch} />
            </Suspense>
          </TabsContent>
        ) : null}
        <TabsContent value="details" className="flex min-h-0 flex-1 flex-col data-[state=inactive]:hidden">
          <Suspense fallback={null}>
            <DetailsPanel room={room} people={people} t={t} />
          </Suspense>
        </TabsContent>
        <TabsContent value="settings" className="flex min-h-0 flex-1 flex-col data-[state=inactive]:hidden">
          <Suspense fallback={null}>
            <SettingsPanel room={room} people={people} t={t} />
          </Suspense>
        </TabsContent>
      </Tabs>
    </ResizablePane>
  ) : null
  return (
    <ChatContext value={contextFor(null)}>
      <section className={cn('min-w-0 flex-1 flex-col', narrow && side !== null && !call ? 'hidden' : 'flex')}>
        <ChatHeader room={room} t={t} narrow={narrow} calls={calls} bare={invited} inCall={call !== null} detailsOpen={panel !== 'closed'} onToggleDetails={() => (room.thread ? chatActions.openThread(room.id, null) : dispatch({ type: 'panel' }))} onOpenPanel={(next) => dispatch({ type: 'panel', panel: next })} onSearch={() => dispatch({ type: 'search', term: search ?? '' })} onCall={start} />
        <div className="flex min-h-0 flex-1 flex-col">{body}</div>
        {showComposer ? <Composer key={`${main?.message.id ?? 'main'}:${draft?.nonce ?? 0}`} roomId={room.id} roomName={room.name} members={room.members} t={t} disabled={!room.canSend} reply={main?.mode === 'reply' ? main.message : null} edit={main?.mode === 'edit' ? main.message : null} initialText={draft?.text ?? ''} onClearReply={clear} onClearEdit={clear} /> : null}
      </section>
      {side}
      {saving ? (
        <Suspense fallback={null}>
          <SaveToFiles message={saving} t={t} onClose={() => dispatch({ type: 'saving', message: null })} />
        </Suspense>
      ) : null}
    </ChatContext>
  )
}
