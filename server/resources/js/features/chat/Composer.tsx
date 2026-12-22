import { useReducer, useState } from 'react'
import type { ChatMember, ChatMessage } from '@/types/api'
import { chatApi } from '@/http/chat'
import { httpApi } from '@/http/client'
import { FileNodePicker, type PickableFile } from '@/ui/FileNodePicker'
import { MessageInput, type InputContext, type InputProgress, type Trigger } from '@/ui/MessageInput'
import { chatActions } from './actions'
import { sizeText } from './clock'
import type { ChatTranslator } from './messages'
import { mentionedIds } from './model/mentions'
import { NO_UPLOAD, uploadReducer } from './model/upload'
import { ShareFileDialog } from './ShareFileDialog'

async function searchFiles(query: string): Promise<PickableFile[]> {
  return (await httpApi.suggest(query)).entries.filter((entry) => !entry.isDir)
}

type Props = {
  roomId: string
  roomName: string
  placeholder?: string
  members: readonly ChatMember[]
  t: ChatTranslator
  disabled?: boolean
  threadRoot?: string | null
  reply: ChatMessage | null
  edit: ChatMessage | null
  initialText?: string
  onClear: () => void
}

export function Composer({ roomId, roomName, placeholder, members, t, disabled = false, threadRoot = null, reply, edit, initialText = '', onClear }: Props) {
  const [sharing, setSharing] = useState<'closed' | 'search' | PickableFile>('closed')
  const [upload, dispatch] = useReducer(uploadReducer, NO_UPLOAD)
  const attached = upload.status === 'done' ? upload.attached : null

  const start = (file: File | undefined) => {
    if (!file) return
    dispatch({ type: 'start', file })
    chatApi
      .upload(file, (percent) => dispatch({ type: 'progress', file, percent }))
      .then((result) => dispatch({ type: 'done', file, attached: result }))
      .catch(() => dispatch({ type: 'fail', file }))
  }

  const submit = (text: string) =>
    new Promise<boolean>((resolve) => {
      const done = {
        onSuccess: () => {
          dispatch({ type: 'remove' })
          onClear()
          resolve(true)
        },
        onError: () => resolve(false),
        onFinish: () => resolve(false),
      }
      if (edit) {
        chatActions.edit(roomId, edit.id, { body: text.trim() }, done)
        return
      }
      chatApi.typing(roomId, { typing: false }).catch(() => undefined)
      chatActions.send(roomId, { body: text.trim(), replyTo: reply?.id ?? null, threadRoot, mentions: mentionedIds(text, members), mediaId: attached?.mediaId ?? null, txn: crypto.randomUUID() }, done)
    })

  const mentions: Trigger = {
    char: '@',
    label: t('chat.members'),
    emptyText: t('chat.mention.none'),
    items: members.filter((member) => member.membership === 'join').map((member) => ({ id: member.userId, label: member.name, detail: `@${member.username}`, avatar: member.name })),
  }
  const context: InputContext | null = edit
    ? { icon: 'edit', text: t('chat.editing'), clearLabel: t('chat.cancelEdit') }
    : reply
      ? { icon: 'reply', text: t('chat.replyingTo', { name: reply.senderName }), detail: reply.body, clearLabel: t('chat.cancelReply') }
      : null
  const file = upload.status === 'uploading' || upload.status === 'failed' ? upload.file : null
  const progress: InputProgress | null = file && {
    state: upload.status === 'failed' ? 'failed' : 'running',
    text: upload.status === 'uploading' ? t('chat.upload.progress', { name: file.name, percent: upload.percent }) : t('chat.upload.failed', { name: file.name }),
    retryLabel: t('chat.upload.retry'),
    cancelLabel: t('chat.upload.cancel'),
    onRetry: () => start(file),
    onCancel: () => dispatch({ type: 'remove' }),
  }

  return (
    <>
      <MessageInput
        label={t('chat.composer.label')}
        placeholder={disabled ? t('chat.composer.disabled') : (placeholder ?? t('chat.composer.placeholder', { room: roomName }))}
        value={edit?.body ?? initialText}
        disabled={disabled}
        onSubmit={submit}
        onTyping={() => void chatApi.typing(roomId, { typing: true }).catch(() => undefined)}
        onCancel={onClear}
        onFiles={edit ? undefined : (files) => start(files[0])}
        context={context}
        triggers={[mentions]}
        attachments={attached ? [{ id: attached.mediaId, name: attached.media.name, detail: sizeText(attached.media.size), removeLabel: t('chat.removeAttachment'), onRemove: () => dispatch({ type: 'remove' }) }] : []}
        progress={progress}
        toolbar={[
          { kind: 'files', label: t('chat.files.attach'), uploadLabel: t('chat.files.upload'), entries: [{ id: 'files', label: t('chat.files.from'), icon: 'folder', onSelect: () => setSharing('search') }], disabled: edit !== null },
          { kind: 'emoji', label: t('chat.emoji') },
        ]}
        texts={{ send: edit ? t('chat.save') : t('chat.send'), failed: t('chat.failedSend') }}
      />
      {sharing === 'search' ? <FileNodePicker title={t('chat.files.share')} placeholder={t('chat.files.search')} emptyText={t('chat.files.none')} search={searchFiles} onPick={setSharing} onClose={() => setSharing('closed')} /> : null}
      {typeof sharing === 'object' ? <ShareFileDialog roomId={roomId} file={sharing} t={t} onClose={() => setSharing('closed')} /> : null}
    </>
  )
}
