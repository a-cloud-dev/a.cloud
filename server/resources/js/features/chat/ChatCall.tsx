import { useState } from 'react'
import type { ChatCallJoin } from '@/types/api'
import { callLabels, useMeetT } from '@/features/meet/light'
import { CallRoom, nextLayout, type CallLayout } from '@/ui/CallRoom'
import type { DeviceChoice } from '@/ui/DevicePreview'
import type { ChatTranslator } from './messages'

type Props = { join: ChatCallJoin; video: boolean; t: ChatTranslator; onLeft: () => void }

export function ChatCall({ join, video, t, onLeft }: Props) {
  const meet = useMeetT()
  const [{ layout, pinned }, setView] = useState<{ layout: CallLayout; pinned: string | null }>({ layout: 'grid', pinned: null })
  const [devices, setDevices] = useState<DeviceChoice>({ micId: '', camId: '', speakerId: '', micOn: true, camOn: true })
  return (
    <CallRoom
      ticket={{ url: join.url, token: join.token }}
      choice={{ ...devices, camOn: video }}
      onChoice={setDevices}
      title={t('chat.call.video')}
      frame="panel"
      layout={layout}
      pinned={pinned}
      onPin={(identity) => setView((view) => ({ ...view, pinned: identity }))}
      onLeft={onLeft}
      onRetry={() => setView({ layout: 'grid', pinned: null })}
      actions={[
        {
          id: 'layout',
          label: layout === 'grid' ? t('chat.call.layout.speaker') : t('chat.call.layout.grid'),
          icon: layout === 'grid' ? 'speaker' : 'grid',
          places: ['more'],
          onRun: () => setView((view) => ({ ...view, layout: nextLayout(view.layout) })),
        },
      ]}
      labels={{
        ...callLabels(meet),
        micOn: t('chat.call.mic.on'),
        micOff: t('chat.call.mic.off'),
        camOn: t('chat.call.camera.on'),
        camOff: t('chat.call.camera.off'),
        screenOn: t('chat.call.screen.on'),
        screenOff: t('chat.call.screen.off'),
        handOn: t('chat.call.hand.on'),
        handOff: t('chat.call.hand.off'),
        connecting: t('chat.call.connecting'),
        reconnecting: t('chat.call.reconnecting'),
        failed: t('chat.call.failed'),
        ended: t('chat.call.ended'),
        retry: t('chat.call.retry'),
        rejoin: t('chat.call.retry'),
        back: t('chat.close'),
        leave: t('chat.call.leave'),
        actionFailed: t('chat.call.failed'),
      }}
    />
  )
}
