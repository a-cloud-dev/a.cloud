import { MicIcon, MicOffIcon, VideoIcon, VideoOffIcon } from 'lucide-react'
import { Avatar } from './Avatar'
import { BarButton } from './call/BarButton'
import { DevicePickers } from './call/DevicePickers'
import { StreamVideo } from './call/MediaTrack'
import { MicLevel } from './call/MicLevel'
import type { DeviceLabels, SwitchLabels } from './call/types'
import { useMediaPreview, type DeviceChoice, type MediaProblem } from './hooks/useMediaPreview'

export type { DeviceChoice } from './hooks/useMediaPreview'

export type DevicePreviewLabels = SwitchLabels & { name: string; you: string; cameraOff: string; mic: string; camera: string; devices: DeviceLabels }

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
    <section className="flex flex-col gap-4">
      <div className="overflow-hidden rounded-lg border border-border bg-card">
        <div className="relative grid aspect-video place-items-center overflow-hidden bg-muted">
          {shown ? (
            <StreamVideo stream={shown} mirror label={labels.you} />
          ) : (
            <div className="flex flex-col items-center gap-3">
              <Avatar name={labels.name} size={96} />
              <p className="max-w-80 text-center text-sm text-muted-foreground">{preview.problem ? problem[preview.problem] : labels.cameraOff}</p>
            </div>
          )}
        </div>
        <div className="flex items-center justify-center gap-1 border-t border-border p-1.5">
          <BarButton size="labelled" icon={value.camOn ? VideoIcon : VideoOffIcon} tone={value.camOn ? 'neutral' : 'off'} label={value.camOn ? labels.camOn : labels.camOff} text={labels.camera} pressed={value.camOn} onClick={() => onChange({ ...value, camOn: !value.camOn })} />
          <BarButton size="labelled" icon={value.micOn ? MicIcon : MicOffIcon} tone={value.micOn ? 'neutral' : 'off'} label={value.micOn ? labels.micOn : labels.micOff} text={labels.mic} pressed={value.micOn} onClick={() => onChange({ ...value, micOn: !value.micOn })} />
        </div>
      </div>
      <DevicePickers devices={preview.devices} choice={value} onChange={onChange} labels={labels.devices} level={<MicLevel stream={preview.stream} />} />
    </section>
  )
}
