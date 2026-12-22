import { CopyIcon, VideoIcon } from 'lucide-react'
import type { MeetAccess, RoomView } from '@/types/api'
import { PageTitle } from '@/ui/AppHeader'
import { Avatar } from '@/ui/Avatar'
import { Button } from '@/ui/Button'
import { DevicePreview, type DeviceChoice } from '@/ui/DevicePreview'
import { copyLink } from '@/ui/hooks/clipboard'
import { notify } from '@/ui/hooks/snackbar'
import { deviceLabels, switchLabels } from './callLabels'
import { useMeetT } from './messages'

type Props = { room: RoomView; access: MeetAccess; choice: DeviceChoice; onChange: (next: DeviceChoice) => void; onJoin: () => void }

export function PreJoin({ room, access, choice, onChange, onJoin }: Props) {
  const t = useMeetT()
  const copy = async () => {
    if (await copyLink(room.link)) notify(t('meet.linkCopied'))
  }
  return (
    <div className="flex min-h-dvh flex-col bg-sidebar text-foreground">
      <main className="mx-auto grid w-full max-w-280 flex-1 content-center gap-6 px-6 py-6 max-md:content-start max-md:gap-4 max-md:p-3 md:grid-cols-3">
        <div className="md:col-span-2">
          <DevicePreview
            value={choice}
            onChange={onChange}
            problem={{ denied: t('meet.prejoin.denied'), unavailable: t('meet.prejoin.unavailable') }}
            labels={{ ...switchLabels(t), name: access.name, you: t('meet.you'), cameraOff: t('meet.prejoin.cameraOff'), mic: t('meet.short.mic'), camera: t('meet.short.camera'), devices: deviceLabels(t) }}
          />
        </div>
        <section className="flex flex-col gap-4 self-start max-md:sticky max-md:bottom-0 max-md:bg-sidebar max-md:py-3">
          <PageTitle>{room.title || t('meet.prejoin.ready')}</PageTitle>
          <div className="flex items-center gap-2.5">
            <Avatar name={access.name} size={32} />
            <p className="min-w-0 truncate text-base">{t('meet.prejoin.joiningAs', { name: access.name })}</p>
          </div>
          <div className="flex flex-col gap-2">
            <Button variant="filled" block className="h-10" icon={VideoIcon} onClick={onJoin}>
              {t('meet.prejoin.joinNow')}
            </Button>
            {room.link ? (
              <Button variant="outlined" block className="h-10" icon={CopyIcon} onClick={() => void copy()}>
                {t('meet.copyLink')}
              </Button>
            ) : null}
          </div>
        </section>
      </main>
    </div>
  )
}
