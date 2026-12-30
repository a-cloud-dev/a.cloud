import { router } from '@inertiajs/react'
import { useT } from '@/i18n'
import { AppMark } from '@/ui/AppMark'
import { Button } from '@/ui/Button'
import { closeTab } from '@/ui/dom/handover'
import { isPluginIcon, PLUGIN_ICON_GLYPHS } from '@/ui/pluginIcons'
import type { Giver } from '@/remote/host/carried'

type Props = { app: string; from: Giver; isTab: boolean }

export function BegunLine({ app, from, isTab }: Props) {
  const t = useT()
  const visit = () => router.visit(from.address)
  const back = () => (isTab ? closeTab(visit) : visit())
  return (
    <div data-slot="begun-line" className="flex shrink-0 items-center gap-2 px-4 pt-1 text-xs text-muted-foreground md:px-6">
      <AppMark src={from.logo} glyph={PLUGIN_ICON_GLYPHS[isPluginIcon(from.icon) ? from.icon : 'folder']} size={16} />
      <span className="min-w-0 truncate">{t('begin.line', { app, from: t('begin.from', { name: from.name }) })}</span>
      <Button variant="quiet" compact aria-label={t('begin.back', { name: from.name })} onClick={back}>
        {t('common.back')}
      </Button>
    </div>
  )
}
