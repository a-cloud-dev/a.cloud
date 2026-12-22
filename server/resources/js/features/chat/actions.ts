import { router } from '@inertiajs/react'
import { notifyFailure } from './failure'
import { chatRefresh } from './refresh'
import type { CreateChatRoom, ShareFileToChat, SetChatNotifications, SetChatRole, UpdateChatRoom, EditChatMessage, InviteChatMember, ReactChatMessage, ReadChatRoom, SendChatMessage } from '@/types/api'

const keep = { preserveScroll: true, preserveState: true, only: ['chat'] }

function failing(done: Done = {}) {
  const failed = () => {
    if (done.onError) done.onError()
    else notifyFailure()
  }
  return {
    onError: failed,
    onHttpException: () => {
      failed()
      return false
    },
    onNetworkError: failed,
  }
}

function opts(done: Done = {}) {
  return { ...keep, onSuccess: done.onSuccess, onFinish: done.onFinish, ...failing(done) }
}

export function roomPath(room: string): string {
  return `/chat/${enc(room)}`
}

const enc = encodeURIComponent

type Done = { onSuccess?: () => void; onError?: () => void; onFinish?: () => void }

export const chatActions = {
  send: (room: string, body: SendChatMessage, done: Done = {}) => router.post(`/chat/rooms/${enc(room)}/messages`, body, opts(done)),
  edit: (room: string, event: string, body: EditChatMessage, done: Done = {}) => router.put(`/chat/rooms/${enc(room)}/messages/${enc(event)}`, body, opts(done)),
  remove: (room: string, event: string) => router.delete(`/chat/rooms/${enc(room)}/messages/${enc(event)}`, opts()),
  react: (room: string, event: string, body: ReactChatMessage) => router.post(`/chat/rooms/${enc(room)}/messages/${enc(event)}/reactions`, body, opts()),
  read: (room: string, body: ReadChatRoom) => router.post(`/chat/rooms/${enc(room)}/read`, body, { ...opts({ onSuccess: chatRefresh.refresh }), only: ['errors'], preserveUrl: true, async: true }),
  invite: (room: string, body: InviteChatMember, done: Done = {}) => router.post(`/chat/rooms/${enc(room)}/members`, body, opts(done)),
  join: (room: string) => router.post(`/chat/rooms/${enc(room)}/join`, {}, { preserveScroll: true, ...failing() }),
  leave: (room: string) => router.post(`/chat/rooms/${enc(room)}/leave`, {}, failing()),
  create: (body: CreateChatRoom, done: Done = {}) => router.post('/chat/rooms', { ...body }, { onSuccess: done.onSuccess, onFinish: done.onFinish, ...failing(done) }),
  openThread: (room: string, event: string | null) => router.get(roomPath(room), event ? { thread: event } : {}, opts()),
  openRoom: (room: string) => router.get(roomPath(room), {}, opts()),
  shareFile: (room: string, body: ShareFileToChat, done: Done = {}) => router.post(`/chat/rooms/${enc(room)}/files`, body, opts(done)),
  search: (room: string, q: string) => router.get(roomPath(room), { q }, opts()),
  history: (room: string, query: { window?: number; around?: string; since?: number }, done: Done = {}) => router.get(roomPath(room), query, opts(done)),
  update: (room: string, body: UpdateChatRoom, done: Done = {}) => router.put(`/chat/rooms/${enc(room)}`, body, opts(done)),
  setRole: (room: string, username: string, body: SetChatRole) => router.put(`/chat/rooms/${enc(room)}/members/${enc(username)}`, body, opts()),
  kick: (room: string, username: string) => router.delete(`/chat/rooms/${enc(room)}/members/${enc(username)}`, opts()),
  ban: (room: string, username: string) => router.post(`/chat/rooms/${enc(room)}/bans/${enc(username)}`, {}, opts()),
  unban: (room: string, username: string) => router.delete(`/chat/rooms/${enc(room)}/bans/${enc(username)}`, opts()),
  notifications: (room: string, body: SetChatNotifications) => router.put(`/chat/rooms/${enc(room)}/notifications`, body, opts()),
}

export const mediaPath = (id: string): string => `/chat/media/${enc(id)}`

export const thumbnailPath = (id: string, size: 256 | 1024): string => `/chat/media/${enc(id)}/thumbnail?size=${size}`
