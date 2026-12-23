import type { PropsOf } from '@a-cloud/ui/contract'
import { useT } from '@/i18n'
import { Diff } from '@/ui/Diff'

export function RemoteDiff({ props }: { props: PropsOf<'Diff'> }) {
  const t = useT()
  return <Diff label={props.label} before={props.before} after={props.after} added={t('plugin.diff.added')} removed={t('plugin.diff.removed')} />
}
