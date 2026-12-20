import { lazy, Suspense } from 'react'
import { ChevronDownIcon, LayoutTemplateIcon, PlusIcon } from 'lucide-react'
import { usePage } from '@inertiajs/react'
import { useT } from '@/i18n'
import { Button, IconButton } from '@/ui/Button'
import { useAppBar, type AppPrimary } from '@/ui/hooks/appBar'
import { useContributedNewEntries } from '@/ui/hooks/newEntries'
import { closeTemplateGallery, requestTemplateGallery, useTemplateGallery } from '@/ui/hooks/useTemplateGallery'
import { Menu, type MenuEntry } from '@/ui/Menu'
import { availableOfficeTemplates } from '@/features/office/light'
import { creations } from './create'

const TemplateGallery = lazy(() => import('@/features/office/TemplateGallery').then((module) => ({ default: module.TemplateGallery })))

type Creating = { primary: AppPrimary | null; entries: MenuEntry[] }

function useCreating(): Creating {
  const t = useT()
  const { props, url } = usePage()
  const path = new URL(url, 'http://local').pathname
  const { primary } = useAppBar()
  const contributed = useContributedNewEntries()
  const ids = new Set(contributed.map((entry) => entry.id))
  const disabled = props.instance?.disabledApps ?? []
  const global: MenuEntry[] = creations(props.calls, disabled, props.pluginEditors)
    .filter((entry) => !ids.has(entry.id) && t(entry.label) !== primary?.label)
    .map((entry) => ({ id: entry.id, label: t(entry.label), icon: entry.icon, onSelect: () => entry.run({ t, path }) }))
  if (!ids.has('templates') && !disabled.includes('files') && availableOfficeTemplates(props.pluginEditors).length > 0) global.push({ id: 'templates', label: t('shell.template.title'), icon: LayoutTemplateIcon, onSelect: () => requestTemplateGallery(null) })
  const here = contributed.filter((entry) => entry.kind !== 'separator')
  return { primary, entries: here.length > 0 ? [...here, { kind: 'separator', id: 'sep-global' }, ...global] : global }
}

export function CreateGallery() {
  const gallery = useTemplateGallery()
  return gallery ? (
    <Suspense fallback={null}>
      <TemplateGallery key={gallery.parentId ?? 'root'} parentId={gallery.parentId} onClose={closeTemplateGallery} />
    </Suspense>
  ) : null
}

export function CreateMenu({ compact = false }: { compact?: boolean }) {
  const t = useT()
  const { primary, entries } = useCreating()
  const all: MenuEntry[] = primary ? [{ id: 'primary', label: primary.label, icon: primary.icon, disabled: primary.disabled, onSelect: primary.run }, ...entries] : entries
  const trigger = compact ? (
    <IconButton icon={PlusIcon} label={t('shell.new')} />
  ) : (
    <Button variant="filled" icon={PlusIcon}>
      {t('shell.new')}
    </Button>
  )
  return <Menu align="end" entries={all} trigger={trigger} />
}

export function SideCreate() {
  const t = useT()
  const { primary, entries } = useCreating()
  if (!primary) {
    return (
      <div className="[&>[data-slot=menu-trigger]]:w-full">
        <Menu
          entries={entries}
          trigger={
            <Button variant="filled" icon={PlusIcon} endIcon={ChevronDownIcon} block>
              {t('shell.new')}
            </Button>
          }
        />
      </div>
    )
  }
  return (
    <div className="flex gap-px">
      <Button variant="filled" icon={primary.icon} disabled={primary.disabled} className="min-w-0 flex-1 rounded-r-none" onClick={primary.run}>
        <span className="truncate">{primary.label}</span>
      </Button>
      <Menu align="end" entries={entries} trigger={<IconButton filled icon={ChevronDownIcon} label={t('shell.new.more')} className="rounded-l-none" />} />
    </div>
  )
}
