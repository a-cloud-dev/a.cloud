import type { EditorExport } from '@/ui/hooks/usePluginEditorBridge'

const pngSignature = [137, 80, 78, 71, 13, 10, 26, 10]

export function acceptsExport(pluginId: string, request: EditorExport): boolean {
  if (request.type === 'acloud:overleaf') {
    return pluginId === 'tex' && request.text.length > 0 && request.text.length <= 2_000_000
  }
  const bytes = new Uint8Array(request.bytes)
  return pluginId === 'diagrams' && bytes.length <= 16_777_216 && pngSignature.every((v, i) => bytes[i] === v)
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
  link.download = filename.replace(/\.[^.]+$/, '') + '.png'
  link.href = URL.createObjectURL(new Blob([request.bytes], { type: 'image/png' }))
  link.click()
  URL.revokeObjectURL(link.href)
}
