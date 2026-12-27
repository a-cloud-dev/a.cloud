import type { Session } from './session.ts'

export const sessions = new Map<string, Session>()

export const openSessions = (): Session[] => [...sessions.values()]
