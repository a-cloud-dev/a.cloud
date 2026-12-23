import { useT } from '@/i18n'
import { ConfirmDialog } from '@/ui/ConfirmDialog'
import { useLeaveGuard } from '@/ui/hooks/useLeaveGuard'

type Props = { asks: (url: URL) => boolean; name?: string; onDiscard: () => void }

export function LeaveGuard({ asks, name, onDiscard }: Props) {
  const t = useT()
  const { asked, stay, leave } = useLeaveGuard(asks)
  if (!asked) return null
  const discard = () => {
    leave()
    onDiscard()
  }
  return <ConfirmDialog title={t('plugin.dock.leave.title')} description={name === undefined ? t('plugin.dock.leave.kept') : t('plugin.dock.leave.body', { name })} confirmLabel={t('plugin.dock.leave.confirm')} cancelLabel={t('common.cancel')} onConfirm={discard} onCancel={stay} />
}
