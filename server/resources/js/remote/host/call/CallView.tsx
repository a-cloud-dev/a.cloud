import { useReducer, useState } from 'react'
import { useT } from '@/i18n'
import { joinCall, leaveCall } from '@/http/calls'
import { Button } from '@/ui/Button'
import { CallRoom, nextLayout, type CallAction, type CallLayout } from '@/ui/CallRoom'
import { DevicePreview, type DeviceChoice } from '@/ui/DevicePreview'
import { Dialog } from '@/ui/Dialog'
import { useAnswer } from '@/ui/hooks/useAnswer'
import { useOnPageHide } from '@/ui/hooks/useWhileMounted'
import { callLabels, previewLabels, problemLabels } from './labels'
import { closeCall, report, type RunningCall } from './store'

const START: DeviceChoice = { micId: '', camId: '', speakerId: '', micOn: true, camOn: true }

type LiveProps = { call: RunningCall; choice: DeviceChoice; onChoice: (next: DeviceChoice) => void }

type Shown = { attempt: number; layout: CallLayout; pinned: string | null; isSmall: boolean }

const SHOWN: Shown = { attempt: 0, layout: 'grid', pinned: null, isSmall: false }

const changed = (shown: Shown, change: Partial<Shown>): Shown => ({ ...shown, ...change })

function Live({ call, choice, onChoice }: LiveProps) {
  const t = useT()
  const [{ attempt, layout, pinned, isSmall }, change] = useReducer(changed, SHOWN)
  const ticket = useAnswer(String(attempt), () => joinCall(call.plugin, { room: call.room, to: call.to }))
  const leave = () => leaveCall(call.plugin, call.room)
  useOnPageHide(leave)
  const size: CallAction = isSmall
    ? { id: 'expand', label: t('call.expand'), icon: 'expand', places: ['title'], onRun: () => change({ isSmall: false }) }
    : { id: 'minimize', label: t('call.minimize'), icon: 'minimize', places: ['title'], onRun: () => change({ isSmall: true }) }
  const arrange: CallAction = {
    id: 'layout',
    label: layout === 'grid' ? t('call.layout.speaker') : t('call.layout.grid'),
    icon: layout === 'grid' ? 'speaker' : 'grid',
    places: ['bar'],
    hotkey: 'l',
    onRun: () => change({ layout: nextLayout(layout) }),
  }
  return (
    <div className={isSmall ? 'fixed inset-x-2 bottom-20 z-40 flex h-64 overflow-hidden rounded-lg border border-border bg-background shadow-lg md:right-4 md:bottom-4 md:left-auto md:h-72 md:w-96' : 'fixed inset-0 z-40'}>
      <CallRoom
        ticket={ticket.failed ? 'failed' : ticket.value}
        choice={choice}
        onChoice={onChoice}
        title={call.title}
        frame={isSmall ? 'panel' : 'window'}
        layout={layout}
        pinned={pinned}
        onPin={(identity) => change({ pinned: identity })}
        onLeft={() => {
          leave()
          closeCall()
        }}
        onRetry={() => change({ attempt: attempt + 1 })}
        onStatus={(status) => (status === 'connected' ? report({ name: 'joined' }) : status === 'ended' ? report({ name: 'ended' }) : undefined)}
        onPeople={(names) => report({ name: 'people', names })}
        actions={[size, arrange]}
        labels={callLabels(t)}
      />
    </div>
  )
}

export default function CallView({ call }: { call: RunningCall }) {
  const t = useT()
  const [choice, setChoice] = useState(START)
  const [isLive, setLive] = useState(false)
  if (isLive) return <Live call={call} choice={choice} onChoice={setChoice} />
  return (
    <Dialog
      open
      fullOnPhone
      width={640}
      title={call.title}
      closeLabel={t('call.cancel')}
      onOpenChange={(open) => (open ? undefined : closeCall())}
      actions={
        <>
          <Button variant="text" onClick={closeCall}>
            {t('call.cancel')}
          </Button>
          <Button onClick={() => setLive(true)}>{t('call.join')}</Button>
        </>
      }
    >
      <DevicePreview value={choice} onChange={setChoice} problem={problemLabels(t)} labels={previewLabels(t)} />
    </Dialog>
  )
}
