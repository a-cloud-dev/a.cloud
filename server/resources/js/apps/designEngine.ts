import type { PluginEditorView } from '@/types/api'

type EngineContribution = Partial<Pick<PluginEditorView, 'pluginId' | 'id' | 'mode' | 'capabilities'>>

export function isHeadlessDesign(editor: EngineContribution | undefined): boolean {
  return editor?.pluginId === 'design'
    && (editor.id === 'design' || editor.id === 'figma-import')
    && editor.mode === 'engine'
    && editor.capabilities?.includes('acloud-design-engine-v1') === true
}

export function canAuthorDesignTextAndFrames(editor: EngineContribution | undefined): boolean {
  return isHeadlessDesign(editor)
    && editor?.capabilities?.includes('acloud-design-authoring-v1') === true
    && !editor.capabilities.some((capability) => /^acloud-design-(?:native-)?live(?:-|$)/.test(capability))
}
