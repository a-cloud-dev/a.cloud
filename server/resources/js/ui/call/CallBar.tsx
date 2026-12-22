import { useState } from 'react'
import { EllipsisIcon, HandIcon, MaximizeIcon, MicIcon, MicOffIcon, MinimizeIcon, PhoneOffIcon, ScreenShareIcon, ScreenShareOffIcon, SettingsIcon, UsersRoundIcon, VideoIcon, VideoOffIcon } from 'lucide-react'
import type { LiveTile } from '../hooks/liveSnapshot'
import { useFullscreenPage } from '../hooks/useFullscreenPage'
import { useDevices, type DeviceChoice } from '../hooks/useMediaPreview'
import { Menu, type MenuEntry } from '../Menu'
import { ACTION_ICONS } from './actionIcons'
import { actionsAt } from './actions'
import { BarButton, countBadge, type BarSize } from './BarButton'
import { audioEntries, cameraEntries } from './deviceMenu'
import { ReactionButton, ReactionRow } from './ReactionButton'
import type { CallAction, CallLabels } from './types'

export type CallBarProps = {
  me: LiveTile | undefined
  ready: boolean
  size: BarSize
  labels: CallLabels
  actions: readonly CallAction[]
  choice: DeviceChoice
  onDevices: ((next: DeviceChoice) => void) | null
  people: { count: number; open: boolean; onToggle: () => void } | null
  onMic: () => void
  onCamera: () => void
  onScreen: () => void
  onHand: () => void
  onReact: (emoji: string) => void
  onSettings: () => void
  onLeave: () => void
}

function Divider() {
  return <span aria-hidden className="mx-1.5 h-7 w-px shrink-0 bg-border" />
}

function MoreMenu({ entries, size, labels }: { entries: readonly MenuEntry[]; size: BarSize; labels: CallLabels }) {
  return <Menu align="end" side={size === 'labelled' ? 'bottom' : 'top'} entries={entries} trigger={<BarButton icon={EllipsisIcon} label={labels.more} text={labels.short.more} size={size} />} />
}

export function CallBar({ me, ready, size, labels, actions, choice, onDevices, people, onMic, onCamera, onScreen, onHand, onReact, onSettings, onLeave }: CallBarProps) {
  const devices = useDevices(labels.devices.unnamed, ready)
  const page = useFullscreenPage()
  const [menuRun, setMenuRun] = useState(0)
  const { short } = labels
  const touch = size === 'touch'
  const micOn = me?.micOn ?? false
  const camOn = me?.camOn ?? false
  const sharing = me?.screen != null
  const hand = me?.handRaised ?? false
  const shareEntry = { id: 'share', label: sharing ? labels.screenOn : labels.screenOff, icon: sharing ? ScreenShareOffIcon : ScreenShareIcon, onSelect: onScreen }
  const extra: MenuEntry[] = touch
    ? [
        {
          kind: 'node',
          id: 'reactions',
          node: (
            <ReactionRow
              label={labels.reactions}
              onPick={(emoji) => {
                onReact(emoji)
                setMenuRun(menuRun + 1)
              }}
            />
          ),
        },
        { kind: 'separator', id: 'after-reactions' },
        { id: 'hand', label: hand ? labels.handOn : labels.handOff, icon: HandIcon, onSelect: onHand },
        ...(page.canShare ? [shareEntry] : []),
        ...(people ? [{ id: 'people', label: labels.people, icon: UsersRoundIcon, shortcut: String(people.count), onSelect: people.onToggle }] : []),
        { kind: 'separator', id: 'after-people' },
      ]
    : []
  const more: MenuEntry[] = [
    ...extra,
    ...actionsAt(actions, 'more').map((action) => ({ id: action.id, label: action.label, icon: ACTION_ICONS[action.icon], shortcut: touch ? undefined : action.hotkey?.toUpperCase(), onSelect: action.onRun })),
    ...(page.available ? [{ id: 'fullscreen', label: page.on ? labels.fullscreenOff : labels.fullscreenOn, icon: page.on ? MinimizeIcon : MaximizeIcon, onSelect: page.toggle }] : []),
    ...(onDevices ? [{ id: 'settings', label: labels.settings, icon: SettingsIcon, onSelect: onSettings }] : []),
  ]
  const camera = (
    <BarButton
      icon={camOn ? VideoIcon : VideoOffIcon}
      label={camOn ? labels.camOn : labels.camOff}
      text={short.camera}
      shortcut="V"
      size={size}
      tone={camOn || !ready ? 'neutral' : 'off'}
      pressed={camOn}
      disabled={!ready}
      onClick={onCamera}
      menu={onDevices && !touch ? { label: labels.cameraMenu, entries: cameraEntries(devices, choice, labels.devices, onDevices) } : undefined}
    />
  )
  const microphone = (
    <BarButton
      icon={micOn ? MicIcon : MicOffIcon}
      label={micOn ? labels.micOn : labels.micOff}
      text={short.mic}
      shortcut="M"
      size={size}
      tone={micOn || !ready ? 'neutral' : 'off'}
      pressed={micOn}
      disabled={!ready}
      onClick={onMic}
      menu={onDevices && !touch ? { label: labels.audioMenu, entries: audioEntries(devices, choice, labels.devices, onDevices) } : undefined}
    />
  )
  const own = actionsAt(actions, 'bar').map((action) => (
    <BarButton key={action.id} icon={ACTION_ICONS[action.icon]} label={action.label} text={action.label} shortcut={action.hotkey?.toUpperCase()} size={size} tone={action.pressed ? 'active' : 'neutral'} pressed={action.pressed} badge={countBadge(action.badge ?? 0)} strong onClick={action.onRun} />
  ))
  const leave = <BarButton icon={PhoneOffIcon} label={labels.leave} text={short.leave} size={size} tone="danger" onClick={onLeave} />
  if (touch) {
    return (
      <div role="toolbar" aria-label={labels.controls} className="flex w-full items-center gap-1.5">
        {camera}
        {microphone}
        {own}
        <span key={menuRun} className="flex flex-1 [&>[data-slot=menu-trigger]]:flex-1">
          <MoreMenu entries={more} size={size} labels={labels} />
        </span>
        {leave}
      </div>
    )
  }
  return (
    <div role="toolbar" aria-label={labels.controls} className="flex items-center gap-0.5">
      {own}
      {people ? <BarButton icon={UsersRoundIcon} label={labels.people} text={short.people} shortcut="P" size={size} tone={people.open ? 'active' : 'neutral'} pressed={people.open} badge={countBadge(people.count, 2)} onClick={people.onToggle} /> : null}
      <ReactionButton label={labels.reactions} text={short.react} size={size} disabled={!ready} onPick={onReact} />
      <BarButton icon={HandIcon} label={hand ? labels.handOn : labels.handOff} text={short.hand} shortcut="H" size={size} tone={hand ? 'active' : 'neutral'} pressed={hand} disabled={!ready} onClick={onHand} />
      {more.length > 0 ? <MoreMenu entries={more} size={size} labels={labels} /> : null}
      <Divider />
      {camera}
      {microphone}
      <BarButton icon={sharing ? ScreenShareOffIcon : ScreenShareIcon} label={sharing ? labels.screenOn : labels.screenOff} text={short.share} shortcut="S" size={size} tone={sharing ? 'active' : 'neutral'} pressed={sharing} disabled={!ready} onClick={onScreen} />
      <Divider />
      {leave}
    </div>
  )
}
