import '@inertiajs/core'
import type { AccessContextView, InstanceInfo, Me, NotificationFeed, PluginApp, Preferences } from './api'

declare module '@inertiajs/core' {
  export interface InertiaConfig {
    sharedPageProps: {
      product: string
      needsMedia?: boolean
      aiEnabled?: boolean
      access?: AccessContextView
      instance?: InstanceInfo
      me: Me | null
      notifications?: NotificationFeed | null
      pluginApps?: PluginApp[]
      preferences?: Preferences | null
    }
    flashDataType: {
      toast?: string
    }
  }
}
