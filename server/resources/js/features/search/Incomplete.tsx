import type { SearchAnswer } from '@/types/api'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'

type Longer = { href: string } | { onClick: () => void }
type State = 'short' | 'running' | 'long'

const TEXT = { short: 'search.incomplete', running: 'search.longer.running', long: 'search.incomplete.still' } as const

export function Incomplete({ answer, state, longer }: { answer: SearchAnswer; state: State; longer: Longer }) {
  const t = useT()
  if (answer.late.length === 0) return null
  return (
    <div role="status" className="flex min-h-9 flex-wrap items-center gap-x-1 px-3 text-xs text-muted-foreground">
      <span>{t(TEXT[state])}</span>
      {state === 'short' ? (
        <Button compact {...longer}>
          {t('search.longer')}
        </Button>
      ) : null}
    </div>
  )
}
