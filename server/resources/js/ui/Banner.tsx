type Props = { colour?: string; src?: string; alt?: string }

export function Banner({ colour, src, alt = '' }: Props) {
  if (colour === undefined && src === undefined) return null
  return (
    <div data-slot="banner" className="h-28 w-full shrink-0 overflow-hidden rounded-md md:h-40" style={{ backgroundColor: colour }}>
      {src === undefined ? alt === '' ? null : <span role="img" aria-label={alt} className="block size-full" /> : <img src={src} alt={alt} className="size-full object-cover" />}
    </div>
  )
}
