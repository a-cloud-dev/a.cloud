import type { ReactNode } from 'react'
import type { DeviceChoice, DeviceLists, DeviceOption } from '../hooks/useMediaPreview'
import { Select } from '../kit/Select'
import type { DeviceLabels } from './types'

type Props = { devices: DeviceLists; choice: DeviceChoice; onChange: (next: DeviceChoice) => void; labels: DeviceLabels }

function options(list: DeviceOption[], fallback: string) {
  return [{ value: '', label: fallback }, ...list.map((device) => ({ value: device.id, label: device.label }))]
}

function Labelled({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex flex-col gap-1">
      <span className="text-xs font-medium text-muted-foreground">{label}</span>
      {children}
    </div>
  )
}

export function DevicePickers({ devices, choice, onChange, labels }: Props) {
  return (
    <div className="mt-3 grid gap-3 sm:grid-cols-3">
      <Labelled label={labels.microphone}>
        <Select field width={190} label={labels.microphone} value={choice.micId} options={options(devices.microphones, labels.standard)} onChange={(micId) => onChange({ ...choice, micId })} />
      </Labelled>
      <Labelled label={labels.camera}>
        <Select field width={190} label={labels.camera} value={choice.camId} options={options(devices.cameras, labels.standard)} onChange={(camId) => onChange({ ...choice, camId })} />
      </Labelled>
      {devices.speakers.length > 0 ? (
        <Labelled label={labels.speaker}>
          <Select field width={190} label={labels.speaker} value={choice.speakerId} options={options(devices.speakers, labels.standard)} onChange={(speakerId) => onChange({ ...choice, speakerId })} />
        </Labelled>
      ) : null}
    </div>
  )
}
