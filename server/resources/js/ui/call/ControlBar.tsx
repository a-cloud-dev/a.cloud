import { HandIcon, MicIcon, MicOffIcon, PhoneOffIcon, PresentationIcon, ScreenShareOffIcon, SettingsIcon, UsersRoundIcon, VideoIcon, VideoOffIcon } from 'lucide-react'
import { cn } from '../cn'
import type { LiveTile } from '../hooks/liveSnapshot'
import { RoundButton } from '../kit/RoundButton'
import { ActionButton } from './ActionButton'
import { ReactionButton } from './ReactionButton'
import type { CallAction, CallLabels } from './types'

type Props = {
  me: LiveTile | undefined
  ready: boolean
  compact: boolean
  labels: CallLabels
  actions: readonly CallAction[]
  peopleCount: number
  peopleOpen: boolean
  onMic: () => void
  onCamera: () => void
  onScreen: () => void
  onHand: () => void
  onReact: (emoji: string) => void
  onPeople: () => void
  onSettings: (() => void) | null
  onLeave: () => void
}

function PeopleButton({ labels, peopleCount, peopleOpen, onPeople }: Pick<Props, 'labels' | 'peopleCount' | 'peopleOpen' | 'onPeople'>) {
  return (
    <span className="relative inline-flex max-sm:hidden">
      <RoundButton icon={UsersRoundIcon} tone={peopleOpen ? 'active' : 'neutral'} label={labels.people} pressed={peopleOpen} onClick={onPeople} />
      {peopleCount > 1 ? (
        <span className="pointer-events-none absolute -top-1 -right-1 min-w-4 rounded-full bg-muted px-1 text-center text-xs font-medium text-foreground tabular-nums ring-1 ring-border">{peopleCount}</span>
      ) : null}
    </span>
  )
}

export function ControlBar({ me, ready, compact, labels, actions, peopleCount, peopleOpen, onMic, onCamera, onScreen, onHand, onReact, onPeople, onSettings, onLeave }: Props) {
  const micOn = me?.micOn ?? false
  const camOn = me?.camOn ?? false
  const sharing = me?.screen != null
  const hand = me?.handRaised ?? false
  const divider = <span aria-hidden className={compact ? 'mx-0.5 h-6 w-px bg-border' : 'mx-1 h-6 w-px bg-border max-sm:hidden'} />
  return (
    <footer className={cn('flex shrink-0 items-center justify-center pt-1', compact ? 'px-3 pb-3 text-foreground' : 'px-4 pb-4 max-sm:px-2 max-sm:pb-3')}>
      <div className={cn('flex items-center rounded-full bg-sidebar/95 shadow-lg ring-1 ring-border backdrop-blur-md', compact ? 'gap-1.5 px-2.5 py-1.5' : 'gap-2 px-3 py-2 max-sm:gap-1.5 max-sm:px-2')}>
        <RoundButton icon={micOn ? MicIcon : MicOffIcon} tone={micOn ? 'neutral' : 'alert'} label={micOn ? labels.micOn : labels.micOff} pressed={micOn} onClick={onMic} />
        <RoundButton icon={camOn ? VideoIcon : VideoOffIcon} tone={camOn ? 'neutral' : 'alert'} label={camOn ? labels.camOn : labels.camOff} pressed={camOn} onClick={onCamera} />
        <RoundButton icon={sharing ? ScreenShareOffIcon : PresentationIcon} tone={sharing ? 'active' : 'neutral'} label={sharing ? labels.screenOn : labels.screenOff} pressed={sharing} onClick={onScreen} />
        <ReactionButton label={labels.reactions} disabled={!ready} onPick={onReact} />
        <RoundButton icon={HandIcon} tone={hand ? 'active' : 'neutral'} label={hand ? labels.handOn : labels.handOff} pressed={hand} onClick={onHand} />
        {compact ? null : divider}
        {actions.map((action) => (
          <ActionButton key={action.id} action={action} wideOnly={!compact} />
        ))}
        {compact ? null : <PeopleButton labels={labels} peopleCount={peopleCount} peopleOpen={peopleOpen} onPeople={onPeople} />}
        {onSettings ? <RoundButton icon={SettingsIcon} label={labels.settings} className="max-sm:hidden" onClick={onSettings} /> : null}
        {divider}
        <RoundButton icon={PhoneOffIcon} tone="danger" wide label={labels.leave} onClick={onLeave} />
      </div>
    </footer>
  )
}
