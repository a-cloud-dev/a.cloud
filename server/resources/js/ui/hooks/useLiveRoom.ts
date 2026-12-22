import { useEffect, useEffectEvent, useState } from 'react'
import type { Room } from 'livekit-client'
import { later } from '../timers'
import {
  HAND_ATTRIBUTE,
  REACTION_KEPT,
  REACTION_TOPIC,
  REACTION_TTL_MS,
  encodeReaction,
  parseReaction,
  readData,
  roomEvents,
  tilesOf,
  writeData,
  type DataSender,
  type LiveReaction,
  type LiveTile,
} from './liveSnapshot'
import type { DeviceChoice } from './useMediaPreview'

export type LiveStatus = 'connecting' | 'connected' | 'reconnecting' | 'ended' | 'failed'
export type DeviceKind = 'audioinput' | 'videoinput' | 'audiooutput'
export type PersonEvent = 'joined' | 'left' | 'hand'
export type LiveTicket = { url: string; token: string }

export type LiveControls = {
  setMic: (on: boolean) => Promise<void>
  setCamera: (on: boolean) => Promise<void>
  setScreen: (on: boolean) => Promise<void>
  setHand: (on: boolean) => Promise<void>
  useDevice: (kind: DeviceKind, id: string) => Promise<void>
  leave: () => Promise<void>
  send: (topic: string, text: string, reliable: boolean) => Promise<void>
  sendReaction: (emoji: string) => Promise<void>
}

type Live = {
  status: LiveStatus
  tiles: LiveTile[]
  controls: LiveControls | null
  reactions: LiveReaction[]
  connectedAt: number | null
}

type Options = {
  ticket: LiveTicket | 'failed' | null
  choice: DeviceChoice
  onStatus: (status: LiveStatus) => void
  onData: (topic: string, from: DataSender, text: string) => void
  onPerson: (event: PersonEvent, name: string) => void
}

const IDLE: Live = { status: 'connecting', tiles: [], controls: null, reactions: [], connectedAt: null }

function withReaction(previous: Live, reaction: LiveReaction): Live {
  return { ...previous, reactions: [...previous.reactions, reaction].slice(-REACTION_KEPT) }
}

function withoutReaction(previous: Live, id: string): Live {
  return { ...previous, reactions: previous.reactions.filter((entry) => entry.id !== id) }
}

function controlsOf(room: Room, rememberReaction: (reaction: LiveReaction) => void): LiveControls {
  const local = room.localParticipant
  return {
    setMic: async (on) => void (await local.setMicrophoneEnabled(on)),
    setCamera: async (on) => void (await local.setCameraEnabled(on)),
    setScreen: async (on) => void (await local.setScreenShareEnabled(on)),
    setHand: (on) => local.setAttributes({ [HAND_ATTRIBUTE]: on ? '1' : '' }),
    useDevice: async (kind, id) => void (await room.switchActiveDevice(kind, id || 'default', id !== '')),
    leave: () => room.disconnect(),
    send: (topic, text, reliable) => local.publishData(writeData(crypto.randomUUID(), text, Date.now()), { reliable, topic }),
    sendReaction: async (emoji) => {
      const reaction: LiveReaction = { id: crypto.randomUUID(), name: local.name || local.identity, emoji, at: Date.now() }
      await local.publishData(encodeReaction(reaction), { reliable: false, topic: REACTION_TOPIC })
      rememberReaction(reaction)
    },
  }
}

export function useLiveRoom({ ticket, choice, onStatus, onData, onPerson }: Options): Live {
  const [live, setLive] = useState<Live>(IDLE)
  const chosen = useEffectEvent(() => choice)
  const report = useEffectEvent(onStatus)
  const receive = useEffectEvent(onData)
  const tell = useEffectEvent(onPerson)
  const { url, token } = ticket === null || ticket === 'failed' ? { url: null, token: null } : ticket
  const status = ticket === 'failed' ? 'failed' : live.status

  useEffect(() => report(status), [status])

  useEffect(() => {
    if (url === null || token === null) return
    let cancelled = false
    let current: Room | null = null
    const timers: Array<() => void> = []
    const pushReaction = (reaction: LiveReaction) => {
      setLive((previous) => withReaction(previous, reaction))
      timers.push(later(() => setLive((previous) => withoutReaction(previous, reaction.id)), REACTION_TTL_MS))
    }
    const run = async () => {
      const lk = await import('livekit-client')
      if (cancelled) return
      const start = chosen()
      const room = new lk.Room({
        adaptiveStream: true,
        dynacast: true,
        audioCaptureDefaults: { deviceId: start.micId || undefined, echoCancellation: true, noiseSuppression: true },
        videoCaptureDefaults: { deviceId: start.camId || undefined, resolution: lk.VideoPresets.h720.resolution },
        publishDefaults: { simulcast: true },
      })
      current = room
      const controls = controlsOf(room, pushReaction)
      room.on(lk.RoomEvent.DataReceived, (payload, participant, _kind, topic) => {
        if (!participant || !topic) return
        const name = participant.name || participant.identity
        if (topic === REACTION_TOPIC) {
          const reaction = parseReaction(payload, name)
          if (reaction) pushReaction(reaction)
          return
        }
        const text = readData(payload)
        if (text !== null) receive(topic, { id: participant.identity, name }, text)
      })
      const announce = (event: PersonEvent, person: { name?: string; identity: string }) => {
        if (!cancelled && room.state === lk.ConnectionState.Connected) tell(event, person.name || person.identity)
      }
      room.on(lk.RoomEvent.ParticipantConnected, (person) => announce('joined', person))
      room.on(lk.RoomEvent.ParticipantDisconnected, (person) => announce('left', person))
      room.on(lk.RoomEvent.ParticipantAttributesChanged, (changed, person) => {
        if (changed[HAND_ATTRIBUTE] === '1' && !person.isLocal) announce('hand', person)
      })
      const refresh = () => setLive((previous) => ({ ...previous, tiles: tilesOf(lk, room) }))
      roomEvents(lk).forEach((event) => room.on(event, refresh))
      room.on(lk.RoomEvent.ConnectionStateChanged, (state) => {
        if (state === lk.ConnectionState.Reconnecting) setLive((previous) => ({ ...previous, status: 'reconnecting' }))
        if (state === lk.ConnectionState.Connected) setLive((previous) => ({ ...previous, status: 'connected' }))
      })
      room.on(lk.RoomEvent.Disconnected, () => setLive((previous) => ({ ...previous, status: 'ended', controls: null })))
      await room.connect(url, token)
      if (start.speakerId) await room.switchActiveDevice('audiooutput', start.speakerId).catch(() => false)
      await room.startAudio().catch(() => undefined)
      await Promise.all([start.micOn ? room.localParticipant.setMicrophoneEnabled(true).catch(() => undefined) : undefined, start.camOn ? room.localParticipant.setCameraEnabled(true).catch(() => undefined) : undefined])
      if (cancelled) return
      setLive((previous) => ({ ...previous, status: 'connected', tiles: tilesOf(lk, room), controls, connectedAt: previous.connectedAt ?? Date.now() }))
    }
    void run().catch(() => {
      if (!cancelled) setLive((previous) => ({ ...previous, status: 'failed', controls: null }))
    })
    return () => {
      cancelled = true
      timers.forEach((cancel) => cancel())
      void current?.disconnect()
    }
  }, [url, token])

  return { ...live, status }
}
