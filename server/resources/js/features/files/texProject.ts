import type { PluginEditorView, TexProjectTemplate } from '@/types/api'

export const texTemplates: readonly TexProjectTemplate[] = ['blank', 'article', 'journal', 'thesis']

export function projectEditors(editors: readonly PluginEditorView[] = []) {
  return editors.filter((editor) =>
    editor.access.state === 'available' && editor.capabilities.includes('edit') && (editor.templates?.length || editor.pluginId === 'tex'),
  )
}
