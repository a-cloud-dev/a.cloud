import { CopyIcon, VideoIcon } from 'lucide-react'
import type { MeetAccess, RoomView } from '@/types/api'
import { PageTitle } from '@/ui/AppHeader'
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
    <div className="min-h-dvh bg-background text-foreground">
      <main className="mx-auto grid min-h-dvh max-w-280 items-center gap-8 px-6 py-6 max-md:gap-4 max-md:p-3 md:grid-cols-5">
        <div className="md:col-span-3">
          <DevicePreview
            value={choice}
            onChange={onChange}
            problem={{ denied: t('meet.prejoin.denied'), unavailable: t('meet.prejoin.unavailable') }}
            labels={{ ...switchLabels(t), name: access.name, you: t('meet.you'), cameraOff: t('meet.prejoin.cameraOff'), devices: deviceLabels(t) }}
          />
        </div>
        <section className="flex flex-col gap-4 md:col-span-2">
          <PageTitle>{room.title || t('meet.prejoin.ready')}</PageTitle>
          <p className="text-sm text-muted-foreground">{t('meet.prejoin.joiningAs', { name: access.name })}</p>
          <div className="flex flex-wrap items-center gap-2.5 pt-1">
            <Button variant="filled" icon={VideoIcon} onClick={onJoin}>
              {t('meet.prejoin.joinNow')}
            </Button>
            {room.link ? (
              <Button variant="outlined" icon={CopyIcon} onClick={() => void copy()}>
                {t('meet.copyLink')}
              </Button>
            ) : null}
          </div>
        </section>
      </main>
    </div>
  )
}
