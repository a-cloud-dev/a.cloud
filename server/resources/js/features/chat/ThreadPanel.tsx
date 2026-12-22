import type { ChatMessage, ChatThread } from '@/types/api'
import { Feed } from '@/ui/Feed'
import { useMinuteClock } from '@/ui/hooks/useMinuteClock'
import { Composer } from './Composer'
import { ChatContext, type MessageContext } from './context'
import { feedItems } from './feedItems'
import type { Target } from './model/target'

type Props = { thread: ChatThread; roomName: string; context: MessageContext; target: Target | null; onClear: () => void }

export function ThreadPanel({ thread, roomName, context, target, onClear }: Props) {
  const now = useMinuteClock()
  const reply: ChatMessage | null = target?.mode === 'reply' ? target.message : null
  const edit: ChatMessage | null = target?.mode === 'edit' ? target.message : null
  return (
    <ChatContext value={context}>
      <div className="flex min-h-0 flex-1 flex-col">
        <Feed key={thread.root.id} label={context.t('chat.threadTitle')} items={feedItems([thread.root, ...thread.replies], null, now, context.t)} stickToBottom />
        <Composer key={edit?.id ?? 'thread'} roomId={context.roomId} roomName={roomName} placeholder={context.t('chat.threadReply')} members={context.members} t={context.t} disabled={!context.canSend} threadRoot={thread.root.id} reply={reply} edit={edit} onClearReply={onClear} onClearEdit={onClear} />
      </div>
    </ChatContext>
  )
}
