import { UploadFailure } from './upload'

export function readXsrfToken(): string | null {
  const match = document.cookie.split('; ').find((part) => part.startsWith('XSRF-TOKEN='))
  return match ? decodeURIComponent(match.slice('XSRF-TOKEN='.length)) : null
}

function parseErrorBody(raw: string): { code?: string; message?: string } {
  try {
    return JSON.parse(raw)
  } catch {
    return {}
  }
}

function postRaw(url: string, file: File, onProgress?: (percent: number) => void): Promise<string> {
  return new Promise((resolve, reject) => {
    const request = new XMLHttpRequest()
    request.open('POST', url)
    const token = readXsrfToken()
    if (token) request.setRequestHeader('X-XSRF-TOKEN', token)
    request.setRequestHeader('Content-Type', file.type || 'application/octet-stream')
    request.setRequestHeader('Accept', 'application/json')
    if (onProgress) {
      request.upload.onprogress = (event) => onProgress(event.lengthComputable ? Math.round((event.loaded / event.total) * 100) : 0)
    }
    request.onload = () => {
      if (request.status >= 200 && request.status < 300) {
        resolve(request.responseText)
        return
      }
      const body = parseErrorBody(request.responseText)
      reject(new UploadFailure(request.status, body.code ?? 'http_error', body.message ?? (request.statusText || `HTTP ${request.status}`)))
    }
    request.onerror = () => reject(new UploadFailure(0, 'network', 'Network error'))
    request.send(file)
  })
}

export function sendBinary<T>(url: string, file: File, onProgress?: (percent: number) => void): Promise<T> {
  return postRaw(url, file, onProgress).then((raw) => JSON.parse(raw))
}

export function sendBinaryVoid(url: string, file: File, onProgress?: (percent: number) => void): Promise<void> {
  return postRaw(url, file, onProgress).then(() => undefined)
}

export function fetchBytes(url: string): Promise<ArrayBuffer> {
  return new Promise((resolve, reject) => {
    const request = new XMLHttpRequest()
    request.open('GET', url)
    request.responseType = 'arraybuffer'
    request.onload = () => {
      if (request.status >= 200 && request.status < 300 && request.response instanceof ArrayBuffer) {
        resolve(request.response)
        return
      }
      reject(new UploadFailure(request.status, 'http_error', request.statusText || `HTTP ${request.status}`))
    }
    request.onerror = () => reject(new UploadFailure(0, 'network', 'Network error'))
    request.send()
  })
}

export function putBinary<T>(url: string, data: Blob | ArrayBuffer | string, contentType = 'application/octet-stream'): Promise<T> {
  return new Promise((resolve, reject) => {
    const request = new XMLHttpRequest()
    request.open('PUT', url)
    const token = readXsrfToken()
    if (token) request.setRequestHeader('X-XSRF-TOKEN', token)
    request.setRequestHeader('Content-Type', contentType)
    request.setRequestHeader('Accept', 'application/json')
    request.onload = () => {
      if (request.status >= 200 && request.status < 300) {
        resolve(JSON.parse(request.responseText))
        return
      }
      const body = parseErrorBody(request.responseText)
      reject(new UploadFailure(request.status, body.code ?? 'http_error', body.message ?? (request.statusText || `HTTP ${request.status}`)))
    }
    request.onerror = () => reject(new UploadFailure(0, 'network', 'Network error'))
    request.send(data)
  })
}
