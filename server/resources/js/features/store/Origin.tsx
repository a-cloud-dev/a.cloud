import { useT } from '@/i18n'

export function Origin({ publisher, source }: { publisher: string; source: string | null }) {
  const t = useT()
  const parts = [publisher === '' ? null : t('store.by', { publisher }), source === null ? null : t('store.cameFrom', { source })]
  const told = parts.filter((part) => part !== null)
  return told.length === 0 ? null : <p className="text-sm text-muted-foreground">{told.join(' · ')}</p>
}
