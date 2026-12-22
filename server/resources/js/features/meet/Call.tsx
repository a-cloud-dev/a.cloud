import { useReducer, useRef } from 'react'
import { router } from '@inertiajs/react'
import type { MeetAccess, RoomView } from '@/types/api'
import { meetApi } from '@/http/meet'
import { openMeetStream } from '@/http/meetStream'
import { CallRoom, type CallAction, type CallRoomCommands } from '@/ui/CallRoom'
import type { DeviceChoice } from '@/ui/DevicePreview'
import { copyLink } from '@/ui/hooks/clipboard'
import { dismissSnackbar, notify, notifyError } from '@/ui/hooks/snackbar'
import { useLoad } from '@/ui/hooks/useLoad'
import { useSubscription } from '@/ui/hooks/useSubscription'
import { AdmissionCards } from './AdmissionCards'
import { CallChat } from './CallChat'
import { callLabels } from './callLabels'
import { CALL_START, callReducer } from './callState'
import { useMeetT } from './messages'

const CHAT = 'chat'

type Props = { room: RoomView; access: MeetAccess; choice: DeviceChoice; onChoice: (next: DeviceChoice) => void; onLeft: () => void }

export function Call({ room, access, choice, onChoice, onLeft }: Props) {
  const t = useMeetT()
  const commands = useRef<CallRoomCommands>(null)
  const ticket = useLoad(() => meetApi.token(room.code), room.code)
  const [{ status, layout, pinned, chatOpen, unread, messages }, dispatch] = useReducer(callReducer, CALL_START)
  useSubscription((changed) => openMeetStream(room.code, changed), () => router.reload({ only: ['access', 'room'] }), status !== 'failed')
  const remember = (name: string, text: string, mine: boolean) => dispatch({ type: 'message', message: { id: crypto.randomUUID(), name, text, at: Date.now(), mine } })
  const showChat = (open: boolean) => {
    if (open) dismissSnackbar()
    dispatch({ type: 'chat', open })
  }
  const send = async (text: string) => {
    if (await commands.current?.send(CHAT, text, true)) remember(access.name, text, true)
    else notifyError(t('meet.chat.failed'))
  }
  const copy = async () => {
    if (await copyLink(room.link)) notify(t('meet.linkCopied'))
  }
  const actions: CallAction[] = [
    { id: 'copy', label: t('meet.copyLink'), icon: 'copy', places: ['title', 'alone'], onRun: () => void copy() },
    { id: 'layout', label: layout === 'grid' ? t('meet.layout.speaker') : t('meet.layout.grid'), icon: layout === 'grid' ? 'speaker' : 'grid', places: ['more'], hotkey: 'l', onRun: () => dispatch({ type: 'layout' }) },
    { id: 'chat', label: t('meet.chat'), icon: 'chat', pressed: chatOpen, badge: unread, hotkey: 'c', onRun: () => showChat(!chatOpen) },
  ]
  const chat = (
    <CallChat
      messages={messages}
      canSend={room.chat || room.host}
      host={room.host}
      chatOn={room.chat}
      onToggle={(on) => router.put(`/meet/${room.code}/chat`, { chat: on }, { only: ['room'], preserveScroll: true, preserveState: true })}
      onSend={(text) => void send(text)}
    />
  )
  return (
    <CallRoom
      ref={commands}
      ticket={ticket.state.kind === 'ready' ? ticket.state.value : ticket.state.kind === 'error' ? 'failed' : null}
      choice={choice}
      onChoice={onChoice}
      title={room.title || room.code}
      layout={layout}
      pinned={pinned}
      onPin={(identity) => dispatch({ type: 'pin', pinned: identity })}
      onLeft={onLeft}
      onRetry={() => {
        dispatch({ type: 'restart' })
        ticket.retry()
      }}
      onStatus={(next) => dispatch({ type: 'status', status: next })}
      side={chatOpen ? { label: t('meet.chat'), title: t('meet.chat.title'), content: chat } : null}
      onSideClose={() => showChat(false)}
      banner={room.host ? <AdmissionCards code={room.code} requests={access.requests} /> : null}
      actions={actions}
      data={{ topics: [CHAT] }}
      onData={(_topic, from, text) => {
        remember(from.name, text, false)
        if (!chatOpen) notify(`${from.name}: ${text.slice(0, 120)}`, { action: { label: t('meet.chat.open'), run: () => showChat(true) }, durationMs: 5000 })
      }}
      labels={callLabels(t)}
    />
  )
}
