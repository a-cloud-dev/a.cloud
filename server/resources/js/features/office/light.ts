import { router } from '@inertiajs/react'
import { FileTextIcon, PresentationIcon, SheetIcon } from 'lucide-react'
import type { Translator } from '@/i18n'
import type { PluginEditorView } from '@/types/api'
import { bundledEngine } from '@/ui/editor/engine/assets'
import type { EngineKind } from '@/ui/editor/engine/types'

const officeTemplates = [
  { id: 'document', label: 'shell.new.document', title: 'office.untitled.docs', icon: FileTextIcon },
  { id: 'spreadsheet', label: 'shell.new.spreadsheet', title: 'office.untitled.sheets', icon: SheetIcon },
  { id: 'presentation', label: 'shell.new.presentation', title: 'office.untitled.slides', icon: PresentationIcon },
] as const

export type OfficeEngineEditor = Pick<PluginEditorView, 'id' | 'mode' | 'access'>

export function officeEnginePlugin<Editor extends OfficeEngineEditor>(kind: EngineKind, editors: readonly Editor[]): Editor | undefined {
  return editors.find((item) => item.mode === 'engine' && item.id === kind && item.access.state === 'available')
}

export function availableOfficeTemplates(editors: readonly OfficeEngineEditor[] = []) {
  return officeTemplates.filter(({ id }) => Boolean(officeEnginePlugin(id, editors) || bundledEngine(id)))
}

export function createOffice(template: (typeof officeTemplates)[number], t: Translator, parentId: number | null = null) {
  router.post('/office', { parentId, kind: template.id, name: t(template.title) })
}
