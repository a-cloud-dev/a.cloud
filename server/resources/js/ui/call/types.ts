import type { ReactNode, Ref } from 'react'
import type { DeviceChoice } from '../hooks/useMediaPreview'
import type { LiveStatus, LiveTicket } from '../hooks/useLiveRoom'
import type { DataSender } from '../hooks/liveSnapshot'

export type CallTicket = LiveTicket
export type CallStatus = LiveStatus
export type CallPerson = DataSender
export type CallLayout = 'grid' | 'speaker'

export type DeviceLabels = {
  microphone: string
  camera: string
  speaker: string
  standard: string
  unnamed: { microphone: string; camera: string; speaker: string }
}

export type SwitchLabels = { micOn: string; micOff: string; camOn: string; camOff: string }

export type CallLabels = SwitchLabels & {
  screenOn: string
  screenOff: string
  handOn: string
  handOff: string
  handRaised: string
  reactions: string
  people: string
  peopleOne: string
  peopleOther: string
  you: string
  youName: string
  presenting: string
  pin: string
  unpin: string
  leave: string
  close: string
  connecting: string
  reconnecting: string
  failedTitle: string
  failed: string
  retry: string
  ended: string
  rejoin: string
  back: string
  actionFailed: string
  settings: string
  settingsTitle: string
  settingsDone: string
  devices: DeviceLabels
  short: { mic: string; camera: string; share: string; hand: string; react: string; people: string; more: string; leave: string }
  controls: string
  more: string
  audioMenu: string
  cameraMenu: string
  fullscreenOn: string
  fullscreenOff: string
  alone: string
  aloneHint: string
  presentingSelf: string
  weak: string
  muted: string
  joined: string
  leftCall: string
  handUp: string
  others: string
  searchPeople: string
}

export type CallActionIcon = 'chat' | 'copy' | 'grid' | 'speaker' | 'minimize' | 'expand'

export type CallPlace = 'title' | 'bar' | 'more' | 'alone'

export type CallAction = {
  id: string
  label: string
  icon: CallActionIcon
  onRun: () => void
  pressed?: boolean
  badge?: number
  hotkey?: string
  places?: readonly CallPlace[]
}

export type CallSide = { label: string; title: string; content: ReactNode }

export type CallRoomCommands = { send: (topic: string, text: string, reliable: boolean) => Promise<boolean> }

export type CallRoomProps = {
  ticket: CallTicket | 'failed' | null
  choice: DeviceChoice
  onChoice?: (next: DeviceChoice) => void
  title: string
  frame?: 'window' | 'panel'
  layout: CallLayout
  pinned: string | null
  onPin: (identity: string | null) => void
  onLeft: () => void
  onRetry?: () => void
  onStatus?: (status: CallStatus) => void
  onPeople?: (names: string[]) => void
  side?: CallSide | null
  onSideClose?: () => void
  banner?: ReactNode
  actions?: readonly CallAction[]
  data?: { topics: readonly string[] }
  onData?: (topic: string, from: CallPerson, text: string) => void
  labels: CallLabels
  ref?: Ref<CallRoomCommands>
}
