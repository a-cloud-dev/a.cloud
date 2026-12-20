import type { PluginEditorView } from '@/types/api'

type EngineContribution = Partial<Pick<PluginEditorView, 'pluginId' | 'id' | 'mode' | 'capabilities'>>

export function isHeadlessDesign(editor: EngineContribution | undefined): boolean {
  return editor?.pluginId === 'design'
    && (editor.id === 'design' || editor.id === 'figma-import')
    && editor.mode === 'engine'
    && editor.capabilities?.includes('acloud-design-engine-v1') === true
}
