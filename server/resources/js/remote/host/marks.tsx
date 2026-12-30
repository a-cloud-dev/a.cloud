import { Fragment, type ReactNode } from 'react'
import { Link } from '@inertiajs/react'
import type { LeadMark, Mark, TrailMark } from '@a-cloud/ui/marks'
import { Avatar, NoAvatar } from '@/ui/Avatar'
import { isOutside } from '@a-cloud/ui/outside'
import { OutsideLink } from '@/ui/OutsideLink'
import { isDrawn } from '@/ui/drawnIcons'
import { PLUGIN_ICON_GLYPHS } from '@/ui/pluginIcons'
import { Icon } from '@/ui/Icon'
import { cn } from '@/ui/cn'
import { Dot, SignalIcon, Tag } from '@/ui/kit/Dot'
import { StatusChip } from '@/ui/kit/StatusChip'
import { Tooltip } from '@/ui/kit/Tooltip'
import { ProgressBar } from '@/ui/ProgressBar'
import { Row } from '@/ui/Stack'
import { Text } from '@/ui/Text'
import { usePageFiles } from './part.ts'
import type { ChosenMark } from './rowMark.tsx'
import { Cover, isCover } from './cover.tsx'
import { fileAddress, type Session } from './session.ts'
import { linkOf } from './linkOf.ts'
import { FilePlaceMark } from './place.tsx'
import { DateMark } from './dates.tsx'

type Of<K extends Mark['kind']> = Extract<Mark, { kind: K }>

const AVATAR_SIZES = { small: 20, medium: 32, large: 64 }
const TOUCHED = 40
const MOST_DOTS = 10
const DRAWN_SIZE = 20

export function IconMark({ icon, label, signal, framed: isAsked, quiet = false }: Omit<Of<'icon'>, 'kind'> & { quiet?: boolean }) {
  const framed = isAsked && !isDrawn(icon)
  const glyph = <Icon icon={PLUGIN_ICON_GLYPHS[icon]} size={isDrawn(icon) ? DRAWN_SIZE : framed ? 14 : 16} />
  return (
    <Tooltip label={label}>
      <span className={framed ? 'inline-flex size-5 shrink-0 items-center justify-center rounded-sm bg-muted' : 'inline-flex shrink-0'}>
        {signal ? (
          <SignalIcon signal={signal} label={label}>
            {glyph}
          </SignalIcon>
        ) : (
          <span role={quiet ? undefined : 'img'} aria-label={quiet ? undefined : label} className="inline-flex text-muted-foreground">
            {glyph}
          </span>
        )}
      </span>
    </Tooltip>
  )
}

export function AvatarMark({ session, name, label, colour, square, showName, file, size = 'small', quiet = false, touch = false }: Omit<Of<'avatar'>, 'kind'> & { session: Session; quiet?: boolean; touch?: boolean }) {
  const files = usePageFiles(session)
  const src = fileAddress(files, file)
  const pixels = touch && !square ? Math.max(TOUCHED, AVATAR_SIZES[size]) : AVATAR_SIZES[size]
  const shown = name ?? label
  const spoken = showName || quiet ? undefined : shown
  return (
    <span className="inline-flex items-center gap-2" style={{ minWidth: pixels }}>
      {name === undefined ? <NoAvatar size={pixels} label={spoken} /> : <Avatar name={name} size={pixels} label={spoken} color={colour} square={square} src={src} />}
      {showName && shown !== undefined ? <Text tone={name === undefined ? 'muted' : undefined}>{shown}</Text> : null}
    </span>
  )
}

type Drawn = Mark | LeadMark | TrailMark | ChosenMark

const textsOf = (marks: readonly Drawn[]): string[] => marks.flatMap((mark) => ('kind' in mark && mark.kind === 'text' ? [mark.text] : []))

const isSaid = (name: string | undefined, texts: readonly string[]): boolean => name !== undefined && texts.some((text) => text.includes(name))

function wordsOf(mark: Mark): string {
  if (mark.kind === 'text') return mark.text
  if (mark.kind === 'date') return String(mark.value)
  return mark.kind === 'avatar' ? (mark.name ?? mark.label ?? '') : mark.label
}

export const spokenIn = (marks: readonly Mark[]): string =>
  marks
    .filter((mark) => mark.kind !== 'avatar' || !isSaid(mark.name ?? mark.label, textsOf(marks)))
    .map(wordsOf)
    .join(' ')

function linked(session: Session, to: string | undefined, content: ReactNode, links: boolean): ReactNode {
  const href = links ? linkOf(session, to) : null
  if (href === null) return content
  const Anchor = isOutside(href) ? OutsideLink : Link
  return (
    <Anchor href={href} className="inline-flex max-w-full min-w-0 rounded-sm no-underline outline-none hover:underline focus-visible:underline focus-visible:ring-2 focus-visible:ring-ring/40">
      {content}
    </Anchor>
  )
}

export function MarkView({ session, mark, links, truncate = false, cell = false, beside = [], touch }: { session: Session; mark: Mark; links: boolean; touch?: boolean; truncate?: boolean; cell?: boolean; beside?: readonly string[] }): ReactNode {
  switch (mark.kind) {
    case 'text':
      return linked(
        session,
        mark.to,
        <Text size={cell ? 'normal' : 'small'} tone={mark.tone} struck={mark.struck} truncate={truncate}>
          {mark.text}
        </Text>,
        links,
      )
    case 'icon':
      return <IconMark {...mark} quiet={isSaid(mark.label, beside)} />
    case 'avatar':
      return <AvatarMark session={session} {...mark} quiet={isSaid(mark.name ?? mark.label, beside)} touch={touch} />
    case 'chip':
      return linked(session, mark.to, <StatusChip label={mark.label} signal={mark.signal} outlined={mark.outlined} tinted={mark.tinted} cut={cell} />, links)
    case 'tag':
      return linked(
        session,
        mark.to,
        <Tag signal={mark.signal} strong={mark.strong} filled={mark.filled} cut={cell ? mark.label : undefined} icon={mark.icon ? <Icon icon={PLUGIN_ICON_GLYPHS[mark.icon]} size={12} /> : undefined}>
          {mark.label}
        </Tag>,
        links,
      )
    case 'progress':
      return (
        <span className="inline-flex w-24 shrink-0">
          <ProgressBar value={mark.value} label={mark.label} />
        </span>
      )
    case 'date':
      return <DateMark value={mark.value} show={mark.show} tone={mark.tone} struck={mark.struck} size={cell ? 'normal' : 'small'} />
    case 'dots':
      return (
        <Tooltip label={mark.label}>
          <span role="img" aria-label={mark.label} className="inline-flex shrink-0 items-center gap-0.5">
            {Array.from({ length: Math.min(mark.count, MOST_DOTS) }, (_, index) => (
              <span key={index} className="size-1 rounded-full bg-muted-foreground" />
            ))}
          </span>
        </Tooltip>
      )
  }
}

function signOf(mark: Drawn): Mark | undefined {
  if (!('kind' in mark && 'signOnNarrow' in mark && mark.signOnNarrow)) return undefined
  if (mark.kind === 'avatar') return { ...mark, showName: false }
  return mark
}

function Sign({ session, mark, links }: { session: Session; mark: Mark; links: boolean }) {
  if (mark.kind === 'avatar') return <Tooltip label={mark.name ?? mark.label}><AvatarMark session={session} {...mark} /></Tooltip>
  if (mark.kind !== 'tag' && mark.kind !== 'chip') return null
  const { label, signal, to } = mark
  const icon = mark.kind === 'tag' ? mark.icon : undefined
  const dot = (
    <Tooltip label={label}>
      <span role="img" aria-label={label} className="inline-flex size-4 items-center justify-center">
        <Dot signal={signal ?? 'gray'} />
      </span>
    </Tooltip>
  )
  return linked(session, to, icon ? <IconMark icon={icon} label={label} signal={signal} /> : dot, links)
}

type MarksProps = { session: Session; marks: readonly Drawn[]; own?: (mark: ChosenMark) => ReactNode; links: boolean; beside?: string; truncate?: boolean; cell?: boolean; wrap?: boolean; touch?: boolean }

export function Marks({ session, marks, own, links, truncate, cell, wrap, beside, touch }: MarksProps) {
  const texts = [...(beside === undefined ? [] : [beside]), ...textsOf(marks)]
  return (
    <Row gap={2} wrap={wrap}>
      {marks.map((mark, index) => {
        if ('kind' in mark && isCover(mark)) return <Cover key={index} session={session} mark={mark} title={beside ?? ''} />
        const shown = !('kind' in mark) ? <Fragment key={mark.key}>{own?.(mark)}</Fragment> : mark.kind === 'place' ? <FilePlaceMark key={index} session={session} file={mark.file} /> : <MarkView key={index} session={session} mark={mark} links={links} truncate={truncate} cell={cell} beside={texts} touch={touch} />
        const sign = signOf(mark)
        if (sign !== undefined)
          return (
            <span key={index} data-slot="sign-on-narrow" className={cn('inline-flex shrink-0', 'hideOnNarrow' in mark && mark.hideOnNarrow && '@max-lg/row:hidden')}>
              <span className="inline-flex @max-3xl/row:hidden">{shown}</span>
              <span className="hidden @max-3xl/row:inline-flex">
                <Sign session={session} mark={sign} links={links} />
              </span>
            </span>
          )
        return 'hideOnNarrow' in mark && mark.hideOnNarrow ? (
          <span key={index} className="inline-flex shrink-0 @max-lg/row:hidden">
            {shown}
          </span>
        ) : (
          shown
        )
      })}
    </Row>
  )
}
