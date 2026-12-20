import type { PluginEditorView, TexProjectTemplate } from '@/types/api'

export const texTemplates: readonly TexProjectTemplate[] = ['blank', 'article', 'journal', 'thesis']

export function canCreateTexProject(editors: readonly Pick<PluginEditorView, 'pluginId'>[] = []): boolean {
  return editors.some((editor) => editor.pluginId === 'tex')
}
