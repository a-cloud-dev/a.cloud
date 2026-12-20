import type { FileEntry, PluginEditorView } from '@/types/api'
import { isHeadlessDesign } from '@/apps/designEngine'
import { DESIGN_PLUGIN, isFigmaImport, isNativeDesign } from './design'

function matchesPluginEditor(entry: Pick<FileEntry, 'name' | 'mime'>, editor: PluginEditorView): boolean {
  if (editor.access.state !== 'available') return false
  if (editor.pluginId === DESIGN_PLUGIN) {
    if (!isHeadlessDesign(editor)) return false
    if (editor.id === 'design' && !isNativeDesign(entry.name)) return false
    if (editor.id === 'figma-import' && !isFigmaImport(entry.name)) return false
    if (editor.id !== 'design' && editor.id !== 'figma-import') return false
  }
  const lower = entry.name.toLowerCase()
  const extMatch = editor.extensions.some((ext) => {
    const clean = ext.toLowerCase()
    return lower.endsWith(clean.startsWith('.') ? clean : `.${clean}`)
  })
  if (extMatch) return true
  return Boolean(entry.mime) && editor.mimeTypes.some((mime) => mime.toLowerCase() === entry.mime.toLowerCase())
}

export function officePath(
  entry: Pick<FileEntry, 'id' | 'name' | 'isDir'> & { mime?: string },
  pluginEditors: readonly PluginEditorView[] = [],
): string | null {
  if (entry.isDir) return null
  const matched = pluginEditors.find((editor) => matchesPluginEditor({ name: entry.name, mime: entry.mime ?? '' }, editor))
  if (matched) {
    if (matched.mode === 'engine' && !isHeadlessDesign(matched)) return `/office/${entry.id}`
    return `/files/${entry.id}/edit/${encodeURIComponent(matched.pluginId)}`
  }
  if (/\.(docx|docm|xlsx|xlsm|pptx|pptm|pdf)$/i.test(entry.name)) {
    return `/office/${entry.id}`
  }
  return null
}
