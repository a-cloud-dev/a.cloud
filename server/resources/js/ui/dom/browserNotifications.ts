export type NotificationState = 'granted' | 'denied' | 'default' | 'unsupported'

export function notificationState(): NotificationState {
  return typeof Notification === 'undefined' ? 'unsupported' : Notification.permission
}

export function requestNotifications(): Promise<NotificationState> {
  if (typeof Notification === 'undefined') return Promise.resolve('unsupported')
  return Notification.requestPermission().then(() => notificationState())
}

export function showNotification(title: string, body: string): void {
  if (notificationState() === 'granted') new Notification(title, { body })
}
