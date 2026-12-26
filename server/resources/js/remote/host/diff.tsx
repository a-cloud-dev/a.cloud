import { Diff } from '@/ui/Diff'
import type { PartProps } from './part.ts'

export function RemoteDiff({ node: { props } }: PartProps<'Diff'>) {
  return <Diff label={props.label} before={props.before} after={props.after} />
}
