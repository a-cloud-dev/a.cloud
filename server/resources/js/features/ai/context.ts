import type { AiContext } from '@/types/api'

function recordOf(value: unknown): Record<string, unknown> {
  return typeof value === 'object' && value !== null ? Object.fromEntries(Object.entries(value)) : {}
}

function stringOf(value: unknown): string | null {
  return typeof value === 'string' && value.trim() !== '' ? value : null
}

function numberOf(value: unknown): number | null {
  return typeof value === 'number' && Number.isFinite(value) ? value : null
}

function appFromPath(path: string): string {
  const first = path.split('/').filter(Boolean)[0]
  return first === 'office' || first === 'files' ? first : 'home'
}

export function detectAiContext(url: string, props: unknown): AiContext {
  const path = new URL(url, 'http://local').pathname
  const root = recordOf(props)
  const editor = recordOf(root.editor)
  const editorFile = recordOf(editor.file)
  const pluginView = recordOf(root.view)
  const pluginFile = recordOf(pluginView.file)
  const pluginEditor = recordOf(pluginView.editor)

  const fileId = numberOf(editorFile.id) ?? numberOf(pluginFile.id)
  const fileKind = stringOf(editor.kind) ?? stringOf(pluginEditor.pluginId)
  const title = stringOf(editorFile.name) ?? stringOf(pluginFile.name)

  return { app: appFromPath(path), path, title, fileId, fileKind, roomId: null, threadId: null, pageId: null }
}
