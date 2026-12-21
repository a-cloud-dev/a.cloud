import { later } from '../timers'
import type { EditorExport } from '@/ui/hooks/usePluginEditorBridge'

const pngSignature = [137, 80, 78, 71, 13, 10, 26, 10]

export function exportFormat(editor: { pluginId: string; capabilities: readonly string[] }) {
  if (editor.capabilities.includes('export:overleaf') || editor.pluginId === 'tex') return 'overleaf'
  if (editor.capabilities.includes('export:png') || editor.pluginId === 'diagrams') return 'png'
  return undefined
}

export function acceptsExport(pluginId: string, request: EditorExport, capabilities: readonly string[] = []): boolean {
  if (request.type === 'acloud:overleaf') {
    return (capabilities.includes('export:overleaf') || pluginId === 'tex') && request.text.length > 0 && request.text.length <= 2_000_000
  }
  if (request.type === 'acloud:export-pdf') {
    const bytes = new Uint8Array(request.bytes)
    return (capabilities.includes('export:pdf') || pluginId === 'tex') && bytes.length <= 16_777_216 && [37, 80, 68, 70, 45].every((v, i) => bytes[i] === v)
  }
  const bytes = new Uint8Array(request.bytes)
  return (capabilities.includes('export:png') || pluginId === 'diagrams') && bytes.length <= 16_777_216 && pngSignature.every((v, i) => bytes[i] === v)
}

export function runExport(request: EditorExport, filename: string) {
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
  const pdf = request.type === 'acloud:export-pdf'
  link.download = filename.replace(/\.[^.]+$/, '') + (pdf ? '.pdf' : '.png')
  link.href = URL.createObjectURL(new Blob([request.bytes], { type: pdf ? 'application/pdf' : 'image/png' }))
  link.click()
  later(() => URL.revokeObjectURL(link.href), 30_000)
}
