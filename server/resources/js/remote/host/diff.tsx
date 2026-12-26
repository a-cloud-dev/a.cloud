import { useT } from '@/i18n'
import { Diff } from '@/ui/Diff'
import type { PartProps } from './part.ts'

export function RemoteDiff({ node: { props } }: PartProps<'Diff'>) {
  const t = useT()
  return <Diff label={props.label} before={props.before} after={props.after} added={t('plugin.diff.added')} removed={t('plugin.diff.removed')} />
}
