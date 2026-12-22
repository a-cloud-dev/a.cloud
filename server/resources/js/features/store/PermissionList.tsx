import type { StorePermissionView } from '@/types/api'
import { useT } from '@/i18n'
import { Icon } from '@/ui/Icon'
import { StatusChip } from '@/ui/kit/StatusChip'
import { permissionIcon } from './permissions'

export function PermissionList({ entries }: { entries: readonly StorePermissionView[] }) {
  const t = useT()
  if (entries.length === 0) return <p className="text-sm text-muted-foreground">{t('store.asksNothing')}</p>
  return (
    <ul aria-label={t('store.allows')} className="m-0 list-none divide-y divide-border p-0">
      {entries.map(({ permission, title, hint, isNew }) => (
        <li key={`${permission.capability} ${permission.resource ?? ''}`} className="flex items-start gap-3 py-3">
          <span className="mt-0.5 text-muted-foreground">
            <Icon icon={permissionIcon(permission.capability)} size={18} />
          </span>
          <span className="grid min-w-0 flex-1 gap-0.5">
            <span className="text-sm font-medium">{title}</span>
            <span className="text-xs text-muted-foreground">{hint}</span>
          </span>
          {isNew ? <StatusChip label={t('store.new')} tone="warning" /> : null}
        </li>
      ))}
    </ul>
  )
}
