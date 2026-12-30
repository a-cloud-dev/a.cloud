import { isSameEdition } from './renewal.ts'
import { isPageOf } from './home.ts'
import type { PluginRef, Session } from './session.ts'

export const sessions = new Map<string, Session>()

export const openSessions = (): Session[] => [...sessions.values()]

export const leaveOthers = (pathname: string): void => openSessions().filter(({ plugin }) => !isPageOf(plugin, pathname)).forEach((session) => session.left())

export const isReplaced = (session: Session, plugin: PluginRef): boolean => sessions.get(plugin.id) !== session && isSameEdition(session.plugin, plugin)
