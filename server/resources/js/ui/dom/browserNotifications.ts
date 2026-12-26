type NotificationState = 'granted' | 'denied' | 'default' | 'unsupported'

export function notificationState(): NotificationState {
  return typeof Notification === 'undefined' ? 'unsupported' : Notification.permission
}

export function showNotification(title: string, body: string): void {
  if (notificationState() === 'granted') new Notification(title, { body })
}
