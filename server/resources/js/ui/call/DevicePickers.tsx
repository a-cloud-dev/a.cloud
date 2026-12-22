import type { ReactNode } from 'react'
import { MicIcon, VideoIcon, Volume2Icon } from 'lucide-react'
import { Icon, type LucideIcon } from '../Icon'
import type { DeviceChoice, DeviceLists, DeviceOption } from '../hooks/useMediaPreview'
import { Select } from '../kit/Select'
import type { DeviceLabels } from './types'

type Props = { devices: DeviceLists; choice: DeviceChoice; onChange: (next: DeviceChoice) => void; labels: DeviceLabels; level?: ReactNode }

function options(list: DeviceOption[], fallback: string) {
  return [{ value: '', label: fallback }, ...list.map((device) => ({ value: device.id, label: device.label }))]
}

function Labelled({ label, icon, children }: { label: string; icon: LucideIcon; children: ReactNode }) {
  return (
    <div className="flex min-w-0 flex-col gap-1.5">
      <span className="flex items-center gap-1.5 text-xs font-medium text-muted-foreground">
        <Icon icon={icon} size={14} />
        {label}
      </span>
      {children}
    </div>
  )
}

export function DevicePickers({ devices, choice, onChange, labels, level }: Props) {
  return (
    <div className="grid gap-3 sm:grid-cols-3">
      <Labelled label={labels.microphone} icon={MicIcon}>
        <Select field width={640} label={labels.microphone} value={choice.micId} options={options(devices.microphones, labels.standard)} onChange={(micId) => onChange({ ...choice, micId })} />
        {level}
      </Labelled>
      <Labelled label={labels.camera} icon={VideoIcon}>
        <Select field width={640} label={labels.camera} value={choice.camId} options={options(devices.cameras, labels.standard)} onChange={(camId) => onChange({ ...choice, camId })} />
      </Labelled>
      {devices.speakers.length > 0 ? (
        <Labelled label={labels.speaker} icon={Volume2Icon}>
          <Select field width={640} label={labels.speaker} value={choice.speakerId} options={options(devices.speakers, labels.standard)} onChange={(speakerId) => onChange({ ...choice, speakerId })} />
        </Labelled>
      ) : null}
    </div>
  )
}
