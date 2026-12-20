import { later } from '../timers'
import type { EditorExport } from '@/ui/hooks/usePluginEditorBridge'

type NativeDesignExport = { type: 'acloud:design-download'; name: string; bytes: ArrayBuffer; requestId?: string }
type Export = EditorExport | NativeDesignExport


const pngSignature = [137, 80, 78, 71, 13, 10, 26, 10]

const MAX_DESIGN_EXPORT = 32 * 1024 * 1024

function validDesignExport(request: NativeDesignExport): boolean {
  const { name, requestId } = request
  const hasControl = [...name].some((char) => char.charCodeAt(0) < 32 || char.charCodeAt(0) === 127)
  if (hasControl || name.length > 200 || name.trim() !== name || name.startsWith('.') || /[\\/\u202a-\u202e\u2066-\u2069]/u.test(name)) return false
  const bytes = new Uint8Array(request.bytes)
  if (bytes.length === 0 || bytes.length > MAX_DESIGN_EXPORT) return false
  const has = (signature: readonly number[]) => signature.every((v, i) => bytes[i] === v)
  const extension = name.slice(name.lastIndexOf('.') + 1).toLowerCase()
  if (requestId && extension !== 'figcraft') return false
  switch (extension) {
    case 'figcraft': return has([0x50, 0x4b, 0x03, 0x04])
    case 'png': return has(pngSignature)
    case 'pdf': return has([37, 80, 68, 70, 45])
    case 'jpg':
    case 'jpeg': return has([0xff, 0xd8, 0xff])
    case 'webp': return has([82, 73, 70, 70]) && new TextDecoder().decode(bytes.subarray(8, 12)) === 'WEBP'
    case 'svg': return /^(?:<\?xml[^>]+>\s*)?<svg[\s>]/i.test(new TextDecoder().decode(bytes.subarray(0, 512)).trimStart())
    default: return false
  }
}

export function acceptsExport(pluginId: string, request: Export): boolean {
  if (request.type === 'acloud:design-download') return pluginId === 'design' && validDesignExport(request)
  if (request.type === 'acloud:overleaf') {
    return pluginId === 'tex' && request.text.length > 0 && request.text.length <= 2_000_000
  }
  if (request.type === 'acloud:export-pdf') {
    const bytes = new Uint8Array(request.bytes)
    return pluginId === 'tex' && bytes.length <= 16_777_216 && [37, 80, 68, 70, 45].every((v, i) => bytes[i] === v)
  }
  const bytes = new Uint8Array(request.bytes)
  return pluginId === 'diagrams' && bytes.length <= 16_777_216 && pngSignature.every((v, i) => bytes[i] === v)
}

export function runExport(request: Export, filename: string) {
  if (request.type === 'acloud:overleaf') {
    const form = document.createElement('form')
    form.method = 'post'
    form.acceptCharset = "UTF-8"
    form.action = 'https://www.overleaf.com/docs'
    form.target = '_blank'
    form.rel = 'noopener noreferrer'
    const source = document.createElement('textarea')
    source.name = 'snip'
    source.value = request.text
    form.hidden = true
    form.append(source)
    document.body.append(form)
    try {
      form.submit()
    } finally {
      form.remove()
    }
    return
  }
  const link = document.createElement('a')
  if (request.type === 'acloud:design-download') {
    link.download = request.name
    const href = URL.createObjectURL(new Blob([request.bytes], { type: 'application/octet-stream' }))
    link.href = href
    document.body.append(link)
    try { link.click() } finally { link.remove() }
    later(() => URL.revokeObjectURL(href), 30_000)
    return
  }
  const pdf = request.type === 'acloud:export-pdf'
  link.download = filename.replace(/\.[^.]+$/, '') + (pdf ? '.pdf' : '.png')
  link.href = URL.createObjectURL(new Blob([request.bytes], { type: pdf ? 'application/pdf' : 'image/png' }))
  link.click()
  later(() => URL.revokeObjectURL(link.href), 30_000)
}
