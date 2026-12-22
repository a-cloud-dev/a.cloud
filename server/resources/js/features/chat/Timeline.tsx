import { useState } from 'react'
import { MessageCircleIcon } from 'lucide-react'
import type { ChatRoomDetail } from '@/types/api'
import { Empty } from '@/ui/Empty'
import { Feed, type FeedItem } from '@/ui/Feed'
import { useInitial } from '@/ui/hooks/useInitial'
import { useMinuteClock } from '@/ui/hooks/useMinuteClock'
import { chatActions } from './actions'
import { JumpDate } from './JumpDate'
import { feedItems } from './feedItems'
import { useMessageContext } from './context'
import { isEmptyRoom } from './model/visit'
import { canLoadEarlier, widerWindow } from './model/history'
import { typingText } from './typing'

const HELLO = 'hello'

type Props = { room: ChatRoomDetail; reveal: { key: string; turn: number } | null; onRead: (eventId: string) => void }

export function Timeline({ room, reveal, onRead }: Props) {
  const { t } = useMessageContext()
  const pinned = useInitial(room.firstUnread)
  const now = useMinuteClock()
  const [loading, setLoading] = useState(false)
  const last = room.messages[room.messages.length - 1]
  const earlier = canLoadEarlier(room.hasMore, room.window)
  const loadEarlier = () => {
    setLoading(true)
    chatActions.history(room.id, { window: widerWindow(room.window) }, { onFinish: () => setLoading(false) })
  }
  const items = feedItems(room.messages, pinned, now, t)
  const hello: FeedItem = {
    key: HELLO,
    content: (
      <div className="px-4 pt-3">
        <Empty layout="note" icon={MessageCircleIcon} title={t('chat.hello.title')} body={t('chat.hello.body')} />
      </div>
    ),
  }
  const start = earlier ? { text: loading ? t('chat.loadingEarlier') : t('chat.loadEarlier'), busy: loading } : room.hasMore ? { text: t('chat.hasMore') } : null
  const typing = typingText(room.typing, t)
  const seen = room.seenBy.length > 0 ? t('chat.seenBy', { names: room.seenBy.join(', ') }) : null
  return (
    <div className="relative flex min-h-0 flex-1 flex-col">
      <div className="absolute top-1 right-2 z-10">
        <JumpDate t={t} onJump={(since) => chatActions.history(room.id, { since })} />
      </div>
      <Feed
        label={room.name}
        items={isEmptyRoom(room.messages) ? [...items, hello] : items}
        stickToBottom
        start={start}
        onReachStart={earlier ? loadEarlier : undefined}
        onSeen={(key) => onRead(key === HELLO ? (last?.id ?? '') : key)}
        scrollTo={reveal}
        unreadFrom={pinned ? { key: pinned, divider: t('chat.unread'), jump: t('chat.jumpUnread') } : null}
        onUnreadMissing={() => (pinned ? chatActions.history(room.id, { around: pinned }) : undefined)}
      />
      <div className="flex h-6 shrink-0 items-center justify-between gap-3 px-4 text-xs text-muted-foreground" aria-live="polite">
        <span className="truncate">{typing}</span>
        <span className="truncate">{seen}</span>
      </div>
    </div>
  )
}
