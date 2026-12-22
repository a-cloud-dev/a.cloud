import type { Participant, Room } from 'livekit-client'

export type LiveKit = typeof import('livekit-client')

export type Attachable = {
  attach: (element: HTMLMediaElement) => HTMLMediaElement
  detach: (element: HTMLMediaElement) => HTMLMediaElement
}

export type LiveTile = {
  identity: string
  name: string
  isLocal: boolean
  micOn: boolean
  camOn: boolean
  speaking: boolean
  handRaised: boolean
  weak: boolean
  camera: Attachable | null
  screen: Attachable | null
  audio: Attachable | null
}

export const HAND_ATTRIBUTE = 'hand'

export function tileOf(lk: LiveKit, participant: Participant): LiveTile {
  const camera = participant.getTrackPublication(lk.Track.Source.Camera)
  const screen = participant.getTrackPublication(lk.Track.Source.ScreenShare)
  const mic = participant.getTrackPublication(lk.Track.Source.Microphone)
  return {
    identity: participant.identity,
    name: participant.name || participant.identity,
    isLocal: participant.isLocal,
    micOn: Boolean(mic && !mic.isMuted),
    camOn: Boolean(camera?.track && !camera.isMuted),
    speaking: participant.isSpeaking,
    handRaised: participant.attributes[HAND_ATTRIBUTE] === '1',
    weak: participant.connectionQuality === lk.ConnectionQuality.Poor || participant.connectionQuality === lk.ConnectionQuality.Lost,
    camera: camera?.track ?? null,
    screen: screen?.track ?? null,
    audio: participant.isLocal ? null : (mic?.track ?? null),
  }
}

export function tilesOf(lk: LiveKit, room: Room): LiveTile[] {
  const remote = [...room.remoteParticipants.values()].map((participant) => tileOf(lk, participant))
  return [...remote, tileOf(lk, room.localParticipant)]
}

export function roomEvents(lk: LiveKit) {
  const event = lk.RoomEvent
  return [
    event.ParticipantConnected,
    event.ParticipantDisconnected,
    event.TrackSubscribed,
    event.TrackUnsubscribed,
    event.TrackMuted,
    event.TrackUnmuted,
    event.TrackPublished,
    event.TrackUnpublished,
    event.LocalTrackPublished,
    event.LocalTrackUnpublished,
    event.ActiveSpeakersChanged,
    event.ParticipantAttributesChanged,
    event.ParticipantNameChanged,
    event.ConnectionQualityChanged,
  ] as const
}

export const CALL_LIMITS = { characters: 2000, messages: 500 } as const

export type DataSender = { id: string; name: string }

export function readData(bytes: Uint8Array): string | null {
  try {
    const body: unknown = JSON.parse(new TextDecoder().decode(bytes))
    if (typeof body !== 'object' || body === null || !('text' in body) || typeof body.text !== 'string') return null
    return body.text.slice(0, CALL_LIMITS.characters)
  } catch {
    return null
  }
}

export function writeData(id: string, text: string, at: number): Uint8Array<ArrayBuffer> {
  return new TextEncoder().encode(JSON.stringify({ id, text: text.slice(0, CALL_LIMITS.characters), at }))
}

export type LiveReaction = { id: string; name: string; emoji: string; at: number }

export const REACTION_TOPIC = 'reaction'
export const REACTION_TTL_MS = 4500
export const REACTION_KEPT = 12
export const CALL_REACTIONS = ['👏', '👍', '❤️', '🎉', '😂'] as const

export function parseReaction(bytes: Uint8Array, name: string): LiveReaction | null {
  try {
    const body: unknown = JSON.parse(new TextDecoder().decode(bytes))
    if (typeof body !== 'object' || body === null || !('id' in body) || !('emoji' in body) || !('at' in body)) return null
    const { id, emoji, at } = body
    if (typeof id !== 'string' || typeof emoji !== 'string' || typeof at !== 'number') return null
    const trimmed = emoji.trim().slice(0, 8)
    if (!trimmed) return null
    return { id, name, emoji: trimmed, at }
  } catch {
    return null
  }
}

export function encodeReaction(reaction: LiveReaction): Uint8Array<ArrayBuffer> {
  return new TextEncoder().encode(JSON.stringify({ id: reaction.id, emoji: reaction.emoji, at: reaction.at }))
}
