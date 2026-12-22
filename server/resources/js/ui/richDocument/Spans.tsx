import { cn } from '../shadcn/utils'
import { safeLink } from './addresses'
import { paintBackground, readableText } from './contrast'
import type { BlockEnv } from './env'
import type { RichSpan } from './types'

function styled(span: RichSpan, env: BlockEnv) {
  const paint = paintBackground(span.background, env.background, env.theme)
  const color = readableText(span.color, paint.background)
  return { color, backgroundColor: paint.css }
}

export function Spans({ spans, env }: { spans: readonly RichSpan[]; env: BlockEnv }) {
  return spans.map((span, index) => {
    const link = safeLink(span.link)
    const classes = cn(span.bold && 'font-semibold', span.italic && 'italic', span.strike && 'line-through', span.code && 'font-mono text-sm', link ? 'text-primary underline' : span.underline && 'underline')
    if (link) {
      return (
        <a key={index} href={link} target="_blank" rel="noopener noreferrer nofollow" referrerPolicy="no-referrer" className={classes}>
          {span.text}
        </a>
      )
    }
    return (
      <span key={index} className={classes} style={styled(span, env)}>
        {span.text}
      </span>
    )
  })
}
