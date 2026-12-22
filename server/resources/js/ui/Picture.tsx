import { cn } from './shadcn/utils'
import { Thumbnail } from './Thumbnail'

const SHAPES = { banner: 'aspect-video', natural: '' }

type Props = { src: string; alt?: string; shape?: keyof typeof SHAPES; framed?: boolean }

export function Picture({ src, alt = '', shape = 'natural', framed = false }: Props) {
  return (
    <span data-slot="picture" className={cn('block overflow-hidden bg-muted', SHAPES[shape], framed && 'rounded-md border border-border', 'w-full')}>
      <Thumbnail src={src} alt={alt} loading="lazy" className={shape === 'natural' ? 'h-auto' : 'object-top-left'} />
    </span>
  )
}

export function Clip({ src, label }: { src: string; label: string }) {
  return <video data-slot="clip" controls preload="metadata" src={src} aria-label={label} className="aspect-16/10 w-full rounded-md border border-border bg-muted" />
}
