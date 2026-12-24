let host: HTMLElement | null = null

export function noticeHost(): HTMLElement {
  if (host?.isConnected) return host
  host = document.createElement('div')
  host.dataset.slot = 'notices'
  host.setAttribute('aria-live', 'assertive')
  host.className = 'pointer-events-none fixed top-3 right-3 left-3 z-2 flex flex-col items-end gap-2 sm:left-auto sm:w-90'
  document.body.append(host)
  return host
}
