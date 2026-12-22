import { ImageIcon } from 'lucide-react'
import { Frame } from '../Box'
import { ownPath, proxied, safeLink } from './addresses'
import type { BlockEnv } from './env'
import type { RichImage } from './types'

function sourceOf(image: RichImage, env: BlockEnv): string | null {
  return ownPath(image.local) ?? (env.proxy && image.remote ? proxied(env.proxy, image.remote) : null)
}

function Picture({ image, env }: { image: RichImage; env: BlockEnv }) {
  const source = sourceOf(image, env)
  if (!source) {
    return (
      <Frame tone="dashed" className="inline-flex max-w-full items-center gap-1.5 px-2 py-1 text-sm text-subtle">
        <ImageIcon className="size-4 shrink-0" aria-hidden="true" />
        <span className="truncate">{image.alt}</span>
      </Frame>
    )
  }
  return <img src={source} alt={image.alt} width={image.width ?? undefined} height={image.height ?? undefined} loading="lazy" referrerPolicy="no-referrer" className="inline-block h-auto max-w-full" />
}

export function ImageView({ image, env }: { image: RichImage; env: BlockEnv }) {
  const link = safeLink(image.link)
  const picture = <Picture image={image} env={env} />
  if (!link) return picture
  return (
    <a href={link} target="_blank" rel="noopener noreferrer nofollow" referrerPolicy="no-referrer">
      {picture}
    </a>
  )
}
