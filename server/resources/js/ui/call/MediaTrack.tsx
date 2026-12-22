import type { Attachable } from '../hooks/liveSnapshot'

type VideoProps = { track: Attachable; mirror?: boolean; contain?: boolean; label?: string }

export function VideoTrack({ track, mirror, contain, label }: VideoProps) {
  return (
    <video
      aria-label={label}
      autoPlay
      playsInline
      muted
      style={{ width: '100%', height: '100%', objectFit: contain ? 'contain' : 'cover', transform: mirror ? 'scaleX(-1)' : undefined }}
      ref={(element) => {
        if (!element) return
        track.attach(element)
        return () => {
          track.detach(element)
        }
      }}
    />
  )
}

export function AudioTrack({ track }: { track: Attachable }) {
  return (
    <audio
      autoPlay
      ref={(element) => {
        if (!element) return
        track.attach(element)
        return () => {
          track.detach(element)
        }
      }}
    />
  )
}

export function StreamVideo({ stream, mirror, label }: { stream: MediaStream; mirror?: boolean; label?: string }) {
  return (
    <video
      aria-label={label}
      autoPlay
      playsInline
      muted
      style={{ width: '100%', height: '100%', objectFit: 'cover', transform: mirror ? 'scaleX(-1)' : undefined }}
      ref={(element) => {
        if (element) element.srcObject = stream
      }}
    />
  )
}
