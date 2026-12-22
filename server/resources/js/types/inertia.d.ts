import '@inertiajs/core'
import type { AccessContextView, InstanceInfo, Me, NotificationFeed, PluginEditorView, PluginNavItem, Preferences, SuiteBadges } from './api'

declare module '@inertiajs/core' {
  export interface InertiaConfig {
    sharedPageProps: {
      product: string
      calls: boolean
      needsMedia?: boolean
      aiEnabled?: boolean
      pluginApps?: PluginNavItem[]
      pluginEditors?: PluginEditorView[]
      access?: AccessContextView
      instance?: InstanceInfo
      me: Me | null
      notifications?: NotificationFeed | null
      badges?: SuiteBadges | null
      preferences?: Preferences | null
    }
    flashDataType: {
      toast?: string
    }
  }
}
