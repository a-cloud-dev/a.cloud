import { useT } from '@/i18n'
import { diffWords, type Part } from './diff/words'

type Props = { label: string; before: string; after: string }

export function Diff({ label, before, after }: Props) {
  const t = useT()
  const draw = (part: Part, index: number) => {
    if (part.kind === 'same') return <span key={index}>{part.text}</span>
    const Mark = part.kind === 'added' ? 'ins' : 'del'
    return (
      <Mark key={index} className={part.kind === 'added' ? 'rounded-sm bg-signal-green/20 no-underline' : 'mr-0.5 rounded-sm bg-signal-red/15 text-muted-foreground line-through'}>
        <span className="sr-only">{part.kind === 'added' ? t('plugin.diff.added') : t('plugin.diff.removed')}: </span>
        {part.text}
      </Mark>
    )
  }
  return (
    <div role="group" aria-label={label} data-slot="diff" className="min-w-0 text-sm leading-6 break-words whitespace-pre-wrap text-foreground">
      {diffWords(before, after).map(draw)}
    </div>
  )
}
