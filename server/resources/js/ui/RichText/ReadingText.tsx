import { useRef } from 'react'
import { useT } from '@/i18n'
import { Disclosure } from '../Disclosure'
import { cn } from '../shadcn/utils'
import { RichText, type RichTextProps } from './RichText'
import { useReading } from './reading'

const INDENTS = ['pl-3', 'pl-6', 'pl-9']

type Props = { headings: ReturnType<typeof useReading>['headings']; at: number; onGo: (index: number) => void }

function Headings({ headings, at, onGo }: Props) {
  return (
    <ol className="flex flex-col border-l border-border">
      {headings.map(({ text, level }, index) => (
        <li key={index}>
          <button
            type="button"
            aria-current={index === at ? 'location' : undefined}
            onClick={() => onGo(index)}
            className={cn('-ml-px flex min-h-dense w-full cursor-pointer items-center border-l-2 border-transparent py-1 text-left text-sm text-muted-foreground outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring/40 pointer-coarse:min-h-11', INDENTS[level], index === at && 'border-primary text-foreground')}
          >
            {text}
          </button>
        </li>
      ))}
    </ol>
  )
}

export function ReadingText(props: RichTextProps) {
  const t = useT()
  const box = useRef<HTMLDivElement>(null)
  const { headings, place, at, go } = useReading(box, JSON.stringify(props.value))
  const list = <Headings headings={headings} at={at} onGo={go} />
  const isBeside = headings.length > 0 && place !== 'top'
  return (
    <div ref={box} data-slot="reading" className="relative w-full min-w-0">
      {headings.length > 0 && place === 'top' ? (
        <nav aria-label={t('rt.toc')} className="mb-4">
          <Disclosure title={t('rt.toc')}>{list}</Disclosure>
        </nav>
      ) : null}
      <div className={cn(isBeside && place === 'inside' && 'pr-64')}>
        <RichText {...props} />
      </div>
      {isBeside ? (
        <div className={cn('absolute top-0 h-full w-64 pl-8', place === 'margin' ? 'left-full' : 'right-0')}>
          <nav aria-label={t('rt.toc')} className="scroll-thin sticky top-4 flex max-h-dvh pb-16 flex-col gap-2 overflow-y-auto">
            <p className="text-xs font-medium text-muted-foreground">{t('rt.toc')}</p>
            {list}
          </nav>
        </div>
      ) : null}
    </div>
  )
}
