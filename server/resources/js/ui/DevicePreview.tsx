import { MicIcon, MicOffIcon, VideoIcon, VideoOffIcon } from 'lucide-react'
import { Avatar } from './Avatar'
import { DevicePickers } from './call/DevicePickers'
import { StreamVideo } from './call/MediaTrack'
import type { DeviceLabels, SwitchLabels } from './call/types'
import { useMediaPreview, type DeviceChoice, type MediaProblem } from './hooks/useMediaPreview'
import { RoundButton } from './kit/RoundButton'

export type { DeviceChoice } from './hooks/useMediaPreview'

export type DevicePreviewLabels = SwitchLabels & { name: string; you: string; cameraOff: string; devices: DeviceLabels }

export type DevicePreviewProps = {
  value: DeviceChoice
  onChange: (next: DeviceChoice) => void
  problem: Record<MediaProblem, string>
  labels: DevicePreviewLabels
}

export function DevicePreview({ value, onChange, problem, labels }: DevicePreviewProps) {
  const preview = useMediaPreview(value, labels.devices.unnamed)
  const shown = value.camOn && preview.stream !== null && preview.stream.getVideoTracks().length > 0 ? preview.stream : null
  return (
    <section>
      <div className="relative grid aspect-video place-items-center overflow-hidden rounded-lg bg-sidebar shadow-md ring-1 ring-border" data-theme="dark">
        {shown ? (
          <StreamVideo stream={shown} mirror label={labels.you} />
        ) : (
          <div className="flex flex-col items-center gap-3">
            <Avatar name={labels.name} size={96} />
            <p className="max-w-5/6 text-center text-sm text-muted-foreground">{preview.problem ? problem[preview.problem] : labels.cameraOff}</p>
          </div>
        )}
        <div className="absolute bottom-3.5 left-1/2 flex -translate-x-1/2 items-center gap-2 rounded-full bg-popover/85 px-2.5 py-1.5 shadow-md ring-1 ring-border backdrop-blur-sm">
          <RoundButton icon={value.micOn ? MicIcon : MicOffIcon} tone={value.micOn ? 'neutral' : 'alert'} label={value.micOn ? labels.micOn : labels.micOff} pressed={value.micOn} onClick={() => onChange({ ...value, micOn: !value.micOn })} />
          <RoundButton icon={value.camOn ? VideoIcon : VideoOffIcon} tone={value.camOn ? 'neutral' : 'alert'} label={value.camOn ? labels.camOn : labels.camOff} pressed={value.camOn} onClick={() => onChange({ ...value, camOn: !value.camOn })} />
        </div>
      </div>
      <DevicePickers devices={preview.devices} choice={value} onChange={onChange} labels={labels.devices} />
    </section>
  )
}
