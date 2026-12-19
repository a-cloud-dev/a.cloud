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
  const first = path.split('/').filter(Boolean)[0] ?? 'home'
  if (first === 'office') return 'office'
  if (first === 'files' || first === 'mail' || first === 'chat' || first === 'calendar' || first === 'wiki' || first === 'projects' || first === 'contacts' || first === 'meet') {
    return first
  }
  return 'home'
}

export function detectAiContext(url: string, props: unknown): AiContext {
  const path = new URL(url, 'http://local').pathname
  const app = appFromPath(path)
  const root = recordOf(props)
  const editor = recordOf(root.editor)
  const editorFile = recordOf(editor.file)
  const pluginView = recordOf(root.view)
  const pluginFile = recordOf(pluginView.file)
  const pluginEditor = recordOf(pluginView.editor)
  const chat = recordOf(root.chat)
  const room = recordOf(chat.room)
  const thread = recordOf(root.thread)
  const page = recordOf(root.page)

  const fileId = numberOf(editorFile.id) ?? numberOf(pluginFile.id)
  const fileKind = stringOf(editor.kind) ?? stringOf(pluginEditor.pluginId)
  const roomId = stringOf(room.id)
  const threadId = numberOf(thread.threadId)
  const pageId = numberOf(page.id)
  const title =
    stringOf(editorFile.name) ??
    stringOf(pluginFile.name) ??
    stringOf(thread.subject) ??
    stringOf(room.name) ??
    stringOf(page.title) ??
    null

  return { app, path, title, fileId, fileKind, roomId, threadId, pageId }
}
