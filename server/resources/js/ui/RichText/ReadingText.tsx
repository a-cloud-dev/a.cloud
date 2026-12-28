import { useLayoutEffect, useRef, type RefObject } from 'react'
import { useT } from '@/i18n'
import { Disclosure } from '../Disclosure'
import { cn } from '../shadcn/utils'
import { RichText, type RichTextProps } from './RichText'
import { useReading } from './reading'

const INDENTS = ['pl-3', 'pl-6', 'pl-9']

const FOOT_ROOM = 64

function scrollOn(box: HTMLElement, by: number): void {
  box.scrollTop += by
}

function useFollowed(list: RefObject<HTMLElement | null>, at: number): void {
  useLayoutEffect(() => {
    const box = list.current
    const marked = box?.querySelector<HTMLElement>('[aria-current]')
    if (!box || !marked) return
    const top = marked.getBoundingClientRect().top - box.getBoundingClientRect().top
    if (top >= 0 && top + marked.offsetHeight <= box.clientHeight - FOOT_ROOM) return
    scrollOn(box, top - (box.clientHeight - marked.offsetHeight) / 2)
  }, [list, at])
}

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
            <span className="min-w-0 hyphens-auto wrap-anywhere">{text}</span>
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
  const isBeside = headings.length > 0 && place.at !== 'top'
  const beside = useRef<HTMLElement>(null)
  useFollowed(beside, isBeside ? at : -1)
  return (
    <div ref={box} data-slot="reading" className="relative w-full min-w-0">
      {headings.length > 0 && place.at === 'top' ? (
        <nav aria-label={t('rt.toc')} className="mb-4">
          <Disclosure title={t('rt.toc')}>{list}</Disclosure>
        </nav>
      ) : null}
      <div className={cn(isBeside && place.at === 'inside' && 'pr-64')}>
        <RichText {...props} />
      </div>
      {isBeside ? (
        <div className={cn('absolute top-0 h-full pl-6', place.at === 'margin' ? 'left-full' : 'right-0')} style={{ width: place.width }}>
          <nav ref={beside} aria-label={t('rt.toc')} className="scroll-thin sticky top-4 flex max-h-dvh pb-16 flex-col gap-2 overflow-y-auto">
            <p className="text-xs font-medium text-muted-foreground">{t('rt.toc')}</p>
            {list}
          </nav>
        </div>
      ) : null}
    </div>
  )
}
