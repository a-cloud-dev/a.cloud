import type { DeviceChoice, DeviceLists, DeviceOption } from '../hooks/useMediaPreview'
import type { MenuEntry } from '../Menu'
import type { DeviceLabels } from './types'

type Field = 'micId' | 'camId' | 'speakerId'

function group(field: Field, title: string, list: readonly DeviceOption[], choice: DeviceChoice, labels: DeviceLabels, onChange: (next: DeviceChoice) => void): MenuEntry[] {
  const options = [{ id: '', label: labels.standard }, ...list]
  return [{ kind: 'heading', id: field, label: title }, ...options.map((device): MenuEntry => ({ id: `${field}:${device.id}`, label: device.label, checked: choice[field] === device.id, onSelect: () => onChange({ ...choice, [field]: device.id }) }))]
}

export function audioEntries(devices: DeviceLists, choice: DeviceChoice, labels: DeviceLabels, onChange: (next: DeviceChoice) => void): MenuEntry[] {
  const microphones = group('micId', labels.microphone, devices.microphones, choice, labels, onChange)
  if (devices.speakers.length === 0) return microphones
  return [...microphones, { kind: 'separator', id: 'speakers' }, ...group('speakerId', labels.speaker, devices.speakers, choice, labels, onChange)]
}

export function cameraEntries(devices: DeviceLists, choice: DeviceChoice, labels: DeviceLabels, onChange: (next: DeviceChoice) => void): MenuEntry[] {
  return group('camId', labels.camera, devices.cameras, choice, labels, onChange)
}
