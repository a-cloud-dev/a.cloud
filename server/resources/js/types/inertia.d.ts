import '@inertiajs/core'
import type { AccessContextView, AiTestResult, Begins, InstalledApp, InstanceInfo, Me, NotificationFeed, Openers, OutgoingTestView, TrashNotice, Preferences } from './api'

declare module '@inertiajs/core' {
  export interface InertiaConfig {
    sharedPageProps: {
      product: string
      language?: string
      needsMedia?: boolean
      aiEnabled?: boolean
      passwordMinLength: number
      access?: AccessContextView
      instance?: InstanceInfo
      me: Me | null
      notifications?: NotificationFeed | null
      installedApps?: InstalledApp[]
      badges?: Partial<Record<string, number>>
      openers?: Openers
      begins?: Begins
      preferences?: Preferences | null
    }
    flashDataType: {
      toast?: string
      aiTest?: AiTestResult
      sendingTest?: OutgoingTestView
      trashed?: TrashNotice
    }
  }
}
