import { useEffect, useState } from 'react'
import { frame } from '../timers'

const STEP_MS = 80

export function loudness(samples: Uint8Array): number {
  if (samples.length === 0) return 0
  const power = samples.reduce((sum, sample) => sum + ((sample - 128) / 128) ** 2, 0) / samples.length
  return Math.min(1, Math.sqrt(power) * 3)
}

export function useMicLevel(stream: MediaStream | null): number {
  const [level, setLevel] = useState(0)
  useEffect(() => {
    if (!stream || stream.getAudioTracks().length === 0) return
    const context = new AudioContext()
    const analyser = context.createAnalyser()
    analyser.fftSize = 512
    const source = context.createMediaStreamSource(stream)
    source.connect(analyser)
    const samples = new Uint8Array(analyser.fftSize)
    let last = 0
    let cancel: () => void = () => undefined
    const read = (time: number) => {
      if (time - last > STEP_MS) {
        last = time
        analyser.getByteTimeDomainData(samples)
        setLevel(loudness(samples))
      }
      cancel = frame(read)
    }
    cancel = frame(read)
    return () => {
      cancel()
      source.disconnect()
      void context.close()
      setLevel(0)
    }
  }, [stream])
  return level
}
