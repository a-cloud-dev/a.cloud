import { useT } from '@/i18n'
import { ConfirmDialog } from '@/ui/ConfirmDialog'
import { useLeaveGuard } from '@/ui/hooks/useLeaveGuard'
import type { PluginRef } from './session.ts'

export function LeaveGuard({ plugin }: { plugin: PluginRef }) {
  const t = useT()
  const { asked, stay, leave } = useLeaveGuard(`/apps/${plugin.id}`)
  if (asked === null) return null
  return <ConfirmDialog title={t('plugin.dock.leave.title')} description={t('plugin.dock.leave.body', { name: plugin.name })} confirmLabel={t('plugin.dock.leave.confirm')} cancelLabel={t('common.cancel')} onConfirm={leave} onCancel={stay} />
}
