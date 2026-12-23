import { useImperativeHandle, useState } from 'react'
import { actionKeys } from './call/actions'
import { CallBar, type CallBarProps } from './call/CallBar'
import { CallHeader } from './call/CallHeader'
import { CallCover, CallStrips } from './call/CallNotice'
import { DeviceDialog } from './call/DeviceDialog'
import { AudioTrack } from './call/MediaTrack'
import { PANEL_START, followSide, type CallPanel } from './call/panelState'
import { PeoplePanel } from './call/PeoplePanel'
import { SidePanel } from './call/SidePanel'
import { Stage } from './call/Stage'
import { fill } from './call/text'
import type { CallRoomProps } from './call/types'
import { cn } from './cn'
import { notify, notifyError } from './hooks/snackbar'
import { useKeyMap } from './hooks/useHotkeys'
import { useLoadOnChange } from './hooks/useLoadOnChange'
import { useLiveRoom, type DeviceKind } from './hooks/useLiveRoom'
import { useIsPhone, useIsTablet } from './hooks/useMediaQuery'
import type { DeviceChoice } from './hooks/useMediaPreview'

export { nextLayout } from './call/layout'
export { CALL_LIMITS } from './hooks/liveSnapshot'
export type { CallAction, CallLabels, CallLayout, CallPerson, CallPlace, CallRoomCommands, CallRoomProps, CallSide, CallStatus, CallTicket } from './call/types'

export function CallRoom(props: CallRoomProps) {
  const [attempt, setAttempt] = useState(0)
  const { ticket, onRetry } = props
  const retry = () => {
    setAttempt(attempt + 1)
    onRetry?.()
  }
  return <Session key={`${attempt}:${ticket === null || ticket === 'failed' ? '' : ticket.token}`} {...props} onRetry={retry} />
}

const CROWD = 10

function Session({ ticket, choice, onChoice, title, frame = 'window', layout, pinned, onPin, onLeft, onRetry, onStatus, onPeople, side = null, onSideClose, banner, actions = [], data, onData, labels, ref }: CallRoomProps & { onRetry: () => void }) {
  const [stored, setPanels] = useState(PANEL_START)
  const panels = followSide(stored, side !== null)
  if (panels !== stored) setPanels(panels)
  const topics = data?.topics ?? []
  const { status, tiles, controls, reactions, connectedAt } = useLiveRoom({
    ticket,
    choice,
    onStatus: (next) => onStatus?.(next),
    onData: (topic, from, text) => (topics.includes(topic) ? onData?.(topic, from, text) : undefined),
    onPerson: (event, name) => (event === 'hand' || tiles.length <= CROWD ? notify(fill({ joined: labels.joined, left: labels.leftCall, hand: labels.handUp }[event], { name }), { durationMs: 3000 }) : undefined),
  })
  useImperativeHandle(ref, () => ({
    send: async (topic, text, reliable) => {
      if (!controls || !topics.includes(topic)) return false
      return controls.send(topic, text, reliable).then(() => true, () => false)
    },
  }))
  const names = tiles.map((tile) => tile.name)
  useLoadOnChange(names.join('\n'), () => (status === 'connected' ? onPeople?.(names) : undefined))
  const compact = frame === 'panel'
  const phone = useIsPhone()
  const tablet = useIsTablet()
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
    switches.filter(([, before, after]) => before !== after).forEach(([kind, , after]) => run(controls?.useDevice(kind, after)))
    onChoice?.(next)
  }
  const closePanels = () => {
    show(null)
    onSideClose?.()
  }
  useKeyMap({ ...actionKeys(actions), m: toggleMic, v: toggleCamera, s: toggleScreen, h: toggleHand, p: togglePeople, Escape: closePanels }, status === 'connected' && !compact)
  const bar: Omit<CallBarProps, 'size'> = {
    me,
    ready: controls !== null,
    labels,
    actions,
    choice,
    onDevices: onChoice ? changeDevices : null,
    people: compact ? null : { count: tiles.length, open: peopleOpen, onToggle: togglePeople },
    onMic: toggleMic,
    onCamera: toggleCamera,
    onScreen: toggleScreen,
    onHand: toggleHand,
    onReact: (emoji) => run(controls?.sendReaction(emoji)),
    onSettings: () => show('settings'),
    onLeave: leave,
  }
  const below = compact || phone
  return (
    <section className={cn('flex flex-col bg-background text-foreground', compact ? 'relative min-h-0 min-w-0 flex-1' : 'fixed inset-0')} aria-label={title}>
      <CallHeader title={title} connectedAt={connectedAt} actions={actions} tall={!below}>
        {below ? null : <CallBar {...bar} size={tablet ? 'icon' : 'labelled'} />}
      </CallHeader>
      <CallStrips status={status} sharing={me?.screen != null} labels={labels} onStop={toggleScreen} />
      <div className="relative flex min-h-0 flex-1">
        <div className="relative flex min-h-0 min-w-0 flex-1 bg-sidebar p-2">
          <Stage tiles={tiles} labels={labels} layout={layout} pinned={pinned} actions={actions} onPin={togglePin} onPeople={togglePeople} reactions={reactions} />
          {banner}
        </div>
        {side ? (
          <SidePanel label={side.label} title={side.title} closeLabel={labels.close} onClose={() => onSideClose?.()}>
            {side.content}
          </SidePanel>
        ) : null}
        {peopleOpen ? <PeoplePanel tiles={tiles} labels={labels} pinned={pinned} onPin={togglePin} onClose={() => show(null)} /> : null}
      </div>
      {tiles.map((tile) => (tile.audio ? <AudioTrack key={tile.identity} track={tile.audio} /> : null))}
      {below ? (
        <footer className="flex shrink-0 justify-center border-t border-border px-2 pt-2 pb-2">
          <CallBar {...bar} size={phone ? 'touch' : 'icon'} />
        </footer>
      ) : null}
      <CallCover status={status} title={title} labels={labels} onRetry={onRetry} onBack={onLeft} />
      {onChoice ? <DeviceDialog open={panels.panel === 'settings'} choice={choice} onChange={changeDevices} onClose={() => show(null)} labels={labels} /> : null}
    </section>
  )
}
