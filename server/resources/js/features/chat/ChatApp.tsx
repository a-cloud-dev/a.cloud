import { useState } from 'react'
import { createPortal } from 'react-dom'
import { MessagesSquareIcon, PlusIcon } from 'lucide-react'
import type { ChatHome } from '@/types/api'
import { useIntent } from '@/features/connect/light'
import { Empty } from '@/ui/Empty'
import { useAppPrimary } from '@/ui/hooks/appBar'
import { useDebouncedCallback } from '@/ui/hooks/useDebouncedCallback'
import { NAV_SLOT, useSlot } from '@/ui/hooks/slot'
import { focusFirst, moveFocus, useKeyMap } from '@/ui/hooks/useHotkeys'
import { usePendingVisit } from '@/ui/hooks/usePendingVisit'
import { useIsTablet } from '@/ui/hooks/useMediaQuery'
import { useSubscription } from '@/ui/hooks/useSubscription'
import { chatActions } from './actions'
import { ChatRoom } from './ChatRoom'
import { useChatT } from './messages'
import { NewChatDialog } from './NewChatDialog'
import { RoomSkeleton } from './RoomSkeleton'
import { ShareToRoomDialog, type SharePayload } from './ShareToRoomDialog'
import { isOpeningOtherRoom } from './model/visit'
import { RoomList } from './RoomList'
import { chatRefresh, openChatUpdates } from './refresh'

type UiState = {
  create: { open: boolean; members: string[]; nonce: number }
  share: SharePayload | null
  draft: { roomId: string; text: string; nonce: number } | null
  autoCall: { roomId: string; video: boolean; nonce: number } | null
}

const INITIAL_UI: UiState = { create: { open: false, members: [], nonce: 0 }, share: null, draft: null, autoCall: null }

export function ChatApp({ chat }: { chat: ChatHome }) {
  const t = useChatT()
  const refresh = useDebouncedCallback(chatRefresh.refresh, 250)
  const [online, setOnline] = useState(true)
  const [ui, setUi] = useState<UiState>(INITIAL_UI)
  const pending = usePendingVisit()
  useSubscription((notify) => openChatUpdates(notify, setOnline), refresh)
  const navSlot = useSlot(NAV_SLOT)
  const narrow = useIsTablet()
  const room = chat.room
  const openNew = (members: string[] = []) => setUi((prev) => ({ ...prev, share: null, create: { open: true, members, nonce: prev.create.nonce + 1 } }))

  useAppPrimary({ label: t('chat.new'), icon: PlusIcon, run: () => openNew() })
  useIntent('chat', (intent) => {
    const file = intent.file
    if (file) {
      setUi((prev) => ({ ...prev, share: { kind: 'file', file } }))
      return
    }
    const text = intent.text
    if (text) {
      setUi((prev) => ({ ...prev, share: { kind: 'text', text } }))
      return
    }
    const usernames = (intent.people ?? []).map((person) => person.username).filter((name): name is string => Boolean(name))
    if (usernames.length === 1) {
      const target = usernames[0]
      const existing = chat.rooms.find((entry) => entry.kind === 'direct' && entry.peer === target && !entry.invited)
      if (existing) {
        if (intent.call && chat.calls) {
          setUi((prev) => ({ ...prev, autoCall: { roomId: existing.id, video: intent.call === 'video', nonce: (prev.autoCall?.nonce ?? 0) + 1 } }))
        }
        if (room?.id !== existing.id) chatActions.openRoom(existing.id)
        return
      }
    }
    openNew(usernames)
  })

  useKeyMap({
    '/': () => focusFirst('nav [role="search"] input'),
    j: () => moveFocus('[data-room]', 1, '[data-room][aria-current]'),
    k: () => moveFocus('[data-room]', -1, '[data-room][aria-current]'),
    Escape: () => (room?.thread ? chatActions.openThread(room.id, null) : undefined),
  })
  const loading = isOpeningOtherRoom(pending, room?.id ?? null)
  const view = room ? chat.rooms.find((entry) => entry.id === room.id) : undefined
  const roomDraft = room && ui.draft?.roomId === room.id ? { text: ui.draft.text, nonce: ui.draft.nonce } : null
  const roomCall = room && ui.autoCall?.roomId === room.id ? { video: ui.autoCall.video, nonce: ui.autoCall.nonce } : null
  const list = <RoomList rooms={chat.rooms} activeId={room?.id ?? null} notifications={chat.notifications} pushEnabled={chat.pushEnabled} online={online} t={t} onCreate={() => openNew()} />
  const dialogs = (
    <>
      <NewChatDialog key={ui.create.nonce} open={ui.create.open} onOpenChange={(open) => setUi((prev) => ({ ...prev, create: { ...prev.create, open } }))} people={chat.people} initialMembers={ui.create.members} t={t} />
      {ui.share ? (
        <ShareToRoomDialog
          payload={ui.share}
          rooms={chat.rooms}
          activeId={room?.id ?? null}
          t={t}
          onPickTextRoom={(roomId, text) => {
            setUi((prev) => ({ ...prev, draft: { roomId, text, nonce: (prev.draft?.nonce ?? 0) + 1 } }))
            if (room?.id !== roomId) chatActions.openRoom(roomId)
          }}
          onSharedFile={(roomId) => {
            if (room?.id !== roomId) chatActions.openRoom(roomId)
          }}
          onNewChat={() => openNew()}
          onClose={() => setUi((prev) => ({ ...prev, share: null }))}
        />
      ) : null}
    </>
  )
  const activeRoom = room ? (
    <ChatRoom
      key={room.id}
      room={room}
      narrow={narrow}
      calls={chat.calls}
      unread={view?.unread ?? 0}
      invited={view?.invited ?? false}
      people={chat.people}
      t={t}
      draft={roomDraft}
      autoCall={roomCall}
      onAutoCallDone={() => setUi((prev) => ({ ...prev, autoCall: null }))}
    />
  ) : null
  if (narrow) {
    return (
      <div className="flex h-full min-h-0 bg-background text-foreground">
        {loading ? <RoomSkeleton t={t} /> : activeRoom ?? <div className="scroll-thin min-w-0 flex-1 overflow-y-auto p-3">{list}</div>}
        {dialogs}
      </div>
    )
  }
  return (
    <div className="flex h-full min-h-0 bg-background text-foreground">
      {navSlot ? createPortal(list, navSlot) : null}
      <main className="flex min-w-0 flex-1">
        {loading ? <RoomSkeleton t={t} /> : activeRoom ?? <Empty layout="fill" icon={MessagesSquareIcon} title={t('chat.empty.title')} body={t('chat.empty.lead')} />}
      </main>
      {dialogs}
    </div>
  )
}
