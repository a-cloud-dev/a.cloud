import { useImperativeHandle, useState } from 'react'
import { actionKeys, actionsAt } from './call/actions'
import { CallCover, CallLine } from './call/CallNotice'
import { CallTopBar } from './call/CallTopBar'
import { ControlBar } from './call/ControlBar'
import { DeviceDialog } from './call/DeviceDialog'
import { AudioTrack } from './call/MediaTrack'
import { PANEL_START, followSide, type CallPanel } from './call/panelState'
import { PeoplePanel } from './call/PeoplePanel'
import { SidePanel } from './call/SidePanel'
import { Stage } from './call/Stage'
import type { CallRoomProps } from './call/types'
import { cn } from './cn'
import { notifyError } from './hooks/snackbar'
import { useKeyMap } from './hooks/useHotkeys'
import { useLiveRoom, type DeviceKind } from './hooks/useLiveRoom'
import type { DeviceChoice } from './hooks/useMediaPreview'

export { nextLayout } from './call/layout'
export { CALL_LIMITS } from './hooks/liveSnapshot'
export type { CallAction, CallLabels, CallLayout, CallPerson, CallRoomCommands, CallRoomProps, CallSide, CallStatus, CallTicket } from './call/types'

export function CallRoom(props: CallRoomProps) {
  const [attempt, setAttempt] = useState(0)
  const { ticket, onRetry } = props
  const retry = () => {
    setAttempt(attempt + 1)
    onRetry?.()
  }
  return <Session key={`${attempt}:${ticket === null || ticket === 'failed' ? '' : ticket.token}`} {...props} onRetry={retry} />
}

function Session({ ticket, choice, onChoice, title, frame = 'window', layout, pinned, onPin, onLeft, onRetry, onStatus, side = null, onSideClose, banner, actions = [], data, onData, labels, ref }: CallRoomProps & { onRetry: () => void }) {
  const [stored, setPanels] = useState(PANEL_START)
  const panels = followSide(stored, side !== null)
  if (panels !== stored) setPanels(panels)
  const topics = data?.topics ?? []
  const { status, tiles, controls, reactions, connectedAt } = useLiveRoom({
    ticket,
    choice,
    onStatus: (next) => onStatus?.(next),
    onData: (topic, from, text) => (topics.includes(topic) ? onData?.(topic, from, text) : undefined),
  })
  useImperativeHandle(ref, () => ({
    send: async (topic, text, reliable) => {
      if (!controls || !topics.includes(topic)) return false
      return controls.send(topic, text, reliable).then(() => true, () => false)
    },
  }))
  const compact = frame === 'panel'
  const me = tiles.find((tile) => tile.isLocal)
  const peopleOpen = panels.panel === 'people' && side === null
  const run = (action: Promise<void> | undefined) => void action?.catch(() => notifyError(labels.actionFailed))
  const show = (panel: CallPanel) => setPanels({ ...panels, panel })
  const toggleMic = () => run(controls?.setMic(!(me?.micOn ?? false)))
  const toggleCamera = () => run(controls?.setCamera(!(me?.camOn ?? false)))
  const toggleScreen = () => run(controls?.setScreen(me?.screen == null))
  const toggleHand = () => run(controls?.setHand(!(me?.handRaised ?? false)))
  const togglePeople = () => {
    if (side) onSideClose?.()
    show(peopleOpen ? null : 'people')
  }
  const togglePin = (identity: string) => onPin(identity === pinned ? null : identity)
  const leave = () => {
    void controls?.leave()
    onLeft()
  }
  const changeDevices = (next: DeviceChoice) => {
    const switches: [DeviceKind, string, string][] = [['audioinput', choice.micId, next.micId], ['videoinput', choice.camId, next.camId], ['audiooutput', choice.speakerId, next.speakerId]]
    switches.filter(([, before, after]) => before !== after && after !== '').forEach(([kind, , after]) => run(controls?.useDevice(kind, after)))
    onChoice?.(next)
  }
  const closePanels = () => {
    show(null)
    onSideClose?.()
  }
  useKeyMap({ ...actionKeys(actions), m: toggleMic, v: toggleCamera, s: toggleScreen, h: toggleHand, p: togglePeople, Escape: closePanels }, status === 'connected' && !compact)
  return (
    <section className={cn('flex flex-col bg-background text-foreground', compact ? 'relative min-h-0 min-w-0 flex-1' : 'fixed inset-0')} data-theme="dark" aria-label={title}>
      <CallTopBar title={title} compact={compact} connectedAt={connectedAt} peopleCount={tiles.length} actions={actions} labels={labels} onPeople={togglePeople} />
      <div className={cn('flex min-h-0 flex-1 gap-3', compact ? 'px-3 py-1.5' : 'px-4 py-2 max-sm:px-2')}>
        <Stage tiles={tiles} labels={labels} layout={layout} pinned={pinned} onPin={togglePin} reactions={reactions} />
        {side ? (
          <SidePanel label={side.label} title={side.title} closeLabel={labels.close} onClose={() => onSideClose?.()}>
            {side.content}
          </SidePanel>
        ) : null}
        {peopleOpen ? <PeoplePanel tiles={tiles} labels={labels} pinned={pinned} onPin={togglePin} onClose={() => show(null)} /> : null}
      </div>
      {tiles.map((tile) => (tile.audio ? <AudioTrack key={tile.identity} track={tile.audio} /> : null))}
      {banner}
      {compact ? <CallLine status={status} labels={labels} onRetry={onRetry} onBack={onLeft} /> : <CallCover status={status} title={title} labels={labels} onRetry={onRetry} onBack={onLeft} />}
      <ControlBar
        me={me}
        ready={controls !== null}
        compact={compact}
        labels={labels}
        actions={actionsAt(actions, 'bar')}
        peopleCount={tiles.length}
        peopleOpen={peopleOpen}
        onMic={toggleMic}
        onCamera={toggleCamera}
        onScreen={toggleScreen}
        onHand={toggleHand}
        onReact={(emoji) => run(controls?.sendReaction(emoji))}
        onPeople={togglePeople}
        onSettings={onChoice ? () => show('settings') : null}
        onLeave={leave}
      />
      {onChoice ? <DeviceDialog open={panels.panel === 'settings'} choice={choice} onChange={changeDevices} onClose={() => show(null)} labels={labels} /> : null}
    </section>
  )
}
