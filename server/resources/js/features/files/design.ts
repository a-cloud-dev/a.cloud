import { router } from '@inertiajs/react'
import type { CreateDesignRequest, PluginEditorView } from '@/types/api'
import { isHeadlessDesign } from '@/apps/designEngine'
import type { Translator } from '@/i18n'

export type DesignEditor = Pick<PluginEditorView, 'pluginId' | 'id' | 'mode' | 'access' | 'extensions' | 'capabilities'>

export const DESIGN_PLUGIN = 'design'

export function isNativeDesign(name: string): boolean {
  return name.toLowerCase().endsWith('.figcraft')
}

export function isFigmaImport(name: string): boolean {
  return name.toLowerCase().endsWith('.fig')
}

export function canCreateDesign(editors: readonly Partial<DesignEditor>[] = []): boolean {
  return editors.some((editor) =>
    editor.pluginId === DESIGN_PLUGIN
    && editor.id === DESIGN_PLUGIN
    && isHeadlessDesign(editor)
    && editor.access?.state === 'available'
    && editor.capabilities?.includes('edit')
    && editor.extensions?.some((extension) => extension.replace(/^\./, '').toLowerCase() === 'figcraft'),
  )
}

export function createDesign(t: Translator, parentId: number | null = null) {
  const input: CreateDesignRequest = { parentId, name: t('shell.new.designUntitled') }
  router.post('/files/designs', input)
}
