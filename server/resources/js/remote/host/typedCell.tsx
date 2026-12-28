import { CommitInput } from '@/ui/CommitInput'
import { focusCellInColumn } from '@/ui/dom/focusCell'
import { useSent } from './draft.ts'
import type { Session } from './session.ts'

type Props = { session: Session; text: string; label: string; end: boolean; commit: (text: string) => number }

export function TypedCell({ session, text, label, end, commit }: Props) {
  const [value, change] = useSent(session, text, commit, 'committed')
  return <CommitInput label={label} value={value} onCommit={change} onEnter={focusCellInColumn} align={end ? 'right' : 'left'} className="text-sm pointer-coarse:text-base [&_input]:text-ellipsis" />
}
