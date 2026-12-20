export function designFileSocketUrl(fileId: number, origin: string): string {
  if (!Number.isSafeInteger(fileId) || fileId <= 0) throw new RangeError('Invalid Design file')
  const url = new URL(`/files/${fileId}/design-live`, origin)
  if (url.protocol === 'https:') url.protocol = 'wss:'
  else if (url.protocol === 'http:') url.protocol = 'ws:'
  else throw new TypeError('Design requires an HTTP origin')
  return url.href
}

export function openDesignFileSocket(fileId: number): WebSocket {
  return new WebSocket(designFileSocketUrl(fileId, window.location.origin))
}
