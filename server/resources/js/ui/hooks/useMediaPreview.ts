import { useEffect, useState } from 'react'

export type DeviceOption = { id: string; label: string }
export type DeviceLists = { microphones: DeviceOption[]; cameras: DeviceOption[]; speakers: DeviceOption[] }
export type MediaProblem = 'denied' | 'unavailable'
export type DeviceChoice = { micId: string; camId: string; speakerId: string; micOn: boolean; camOn: boolean }

const NO_DEVICES: DeviceLists = { microphones: [], cameras: [], speakers: [] }

function describe(devices: MediaDeviceInfo[], kind: MediaDeviceKind, fallback: string): DeviceOption[] {
  return devices.filter((device) => device.kind === kind && device.deviceId && device.deviceId !== 'default' && device.deviceId !== 'communications').map((device, index) => ({ id: device.deviceId, label: device.label || `${fallback} ${index + 1}` }))
}

function constraint(on: boolean, id: string): MediaTrackConstraints | boolean {
  return on ? (id ? { deviceId: { exact: id } } : true) : false
}

type Snapshot = { stream: MediaStream | null; problem: MediaProblem | null }

type Names = { microphone: string; camera: string; speaker: string }

export function useDevices({ microphone, camera, speaker }: Names, ready: unknown): DeviceLists {
  const [devices, setDevices] = useState<DeviceLists>(NO_DEVICES)
  useEffect(() => {
    const media = navigator.mediaDevices
    if (!media) return
    const refresh = () => {
      void media.enumerateDevices().then((found) => setDevices({ microphones: describe(found, 'audioinput', microphone), cameras: describe(found, 'videoinput', camera), speakers: describe(found, 'audiooutput', speaker) }))
    }
    refresh()
    media.addEventListener('devicechange', refresh)
    return () => media.removeEventListener('devicechange', refresh)
  }, [microphone, camera, speaker, ready])
  return devices
}

export function useMediaPreview(choice: DeviceChoice, names: Names): Snapshot & { devices: DeviceLists } {
  const [snapshot, setSnapshot] = useState<Snapshot>({ stream: null, problem: null })
  const devices = useDevices(names, snapshot.stream)
  const { micOn, camOn, micId, camId } = choice

  useEffect(() => {
    const media = navigator.mediaDevices
    let stopped = false
    let opened: MediaStream | null = null
    const open = async (): Promise<Snapshot> => {
      if (!media) return { stream: null, problem: 'unavailable' }
      if (!micOn && !camOn) return { stream: null, problem: null }
      try {
        opened = await media.getUserMedia({ audio: constraint(micOn, micId), video: constraint(camOn, camId) })
        return { stream: opened, problem: null }
      } catch (cause) {
        const denied = cause instanceof DOMException && (cause.name === 'NotAllowedError' || cause.name === 'SecurityError')
        return { stream: null, problem: denied ? 'denied' : 'unavailable' }
      }
    }
    void open().then((next) => {
      if (stopped) opened?.getTracks().forEach((track) => track.stop())
      else setSnapshot(next)
    })
    return () => {
      stopped = true
      opened?.getTracks().forEach((track) => track.stop())
    }
  }, [micOn, camOn, micId, camId])

  return { ...snapshot, devices }
}
