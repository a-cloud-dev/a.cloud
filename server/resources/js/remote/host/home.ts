import type { PluginRef } from './session.ts'

export const isPageOf = ({ id }: Pick<PluginRef, 'id'>, pathname: string): boolean => pathname === `/apps/${id}` || pathname.startsWith(`/apps/${id}/`)

export const isHome = (plugin: PluginRef): boolean => isPageOf(plugin, location.pathname)
