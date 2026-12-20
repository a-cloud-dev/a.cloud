import { useState } from 'react'
import { router, usePage } from '@inertiajs/react'
import { useT } from '@/i18n'
import { useLocale } from '@/i18n/locale'
import { Dialog } from '@/ui/Dialog'
import { PanelTabs } from '@/ui/PanelTabs'
import { Tile } from '@/ui/Tile'
import { templateGroups, templateImage, templateLabel, type TemplateId, type TemplateKind } from './templateCatalog'
import { availableOfficeTemplates } from './light'

type Props = { parentId: number | null; onClose: () => void }

export function TemplateGallery({ parentId, onClose }: Props) {
  const t = useT()
  const locale = useLocale()
  const { props } = usePage()
  const [selected, setSelected] = useState<TemplateKind>('document')
  const templates = availableOfficeTemplates(props.pluginEditors)
  const current = templates.find((entry) => entry.id === selected) ?? templates[0]
  if (!current) return null
  const { id: kind, icon: Icon } = current
  const tabs = templates.map((entry) => ({ id: entry.id, label: t(entry.label) }))

  const create = (id?: TemplateId) => {
    const name = id ? t(templateLabel(id)) : t(current.title)
    router.post('/office', { parentId, kind, name, ...(id ? { template: `${id}-${locale}` } : {}) }, { onSuccess: onClose })
  }

  return (
    <Dialog open onOpenChange={(open) => { if (!open) onClose() }} title={t('shell.template.title')} closeLabel={t('common.close')} width={960}>
      <div className="flex min-h-0 flex-col gap-4">
        <PanelTabs value={kind} tabs={tabs} onChange={(value) => { const next = templates.find((entry) => entry.id === value); if (next) setSelected(next.id) }} />
        <div className="grid grid-cols-2 gap-3 overflow-y-auto p-1 sm:grid-cols-3 lg:grid-cols-4">
          <Tile flush onClick={() => create()} title={t('shell.template.blank')} className="hover:border-primary">
            <span className="grid aspect-4/3 place-items-center bg-muted text-muted-foreground"><Icon className="size-8" /></span>
          </Tile>
          {templateGroups[kind].map((id) => (
            <Tile key={id} flush onClick={() => create(id)} title={t(templateLabel(id))} className="hover:border-primary">
              <span className="grid aspect-4/3 w-full items-center overflow-hidden border-b border-border bg-muted">
                <img src={templateImage(id, locale)} alt="" className={kind === 'document' ? 'aspect-4/3 w-full object-cover object-top' : 'w-full'} />
              </span>
            </Tile>
          ))}
        </div>
      </div>
    </Dialog>
  )
}
