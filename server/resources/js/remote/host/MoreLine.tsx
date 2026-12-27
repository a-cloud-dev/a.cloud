import { useT } from '@/i18n'
import type { TreeNode } from '@a-cloud/ui/check'

export function MoreLine({ of }: { of: TreeNode | undefined }) {
  const t = useT()
  return of?.more ? <p className="py-2 text-sm text-muted-foreground">{t('plugin.more', of.more)}</p> : null
}
