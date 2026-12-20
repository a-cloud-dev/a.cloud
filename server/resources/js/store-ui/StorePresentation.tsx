import { useRef, useState, type ComponentProps, type MouseEventHandler, type ReactNode } from 'react'
import { Card } from '../ui/Card'
import { Button } from '../ui/shadcn/button'
import './store-presentation.css'

type ActionProps = ComponentProps<typeof Button> & {
  href?: string
  onNavigate?: MouseEventHandler<HTMLAnchorElement>
  newTab?: boolean
}

export function StoreAction({ href, onNavigate, newTab, children, className = '', variant = 'outline', ...props }: ActionProps) {
  const styling = `store-action ${className}`.trim()
  return href ? (
    <Button asChild variant={variant} className={styling} {...props}>
      <a href={href} onClick={onNavigate} target={newTab ? '_blank' : undefined} rel={newTab ? 'noopener' : undefined}>{children}</a>
    </Button>
  ) : (
    <Button type="button" variant={variant} className={styling} {...props}>{children}</Button>
  )
}

export function StoreBadge({ children }: { children: ReactNode }) {
  return <span className="store-badge">{children}</span>
}

type IdentityProps = {
  name: string
  icon?: string | null
  heading?: 'h1' | 'h2' | 'h3' | 'h4'
  headingId?: string
  eyebrow?: ReactNode
  description?: ReactNode
  descriptionLanguage?: string
}

export function StoreIdentity({ name, icon, heading: Heading = 'h3', headingId, eyebrow, description, descriptionLanguage }: IdentityProps) {
  const [unavailable, setUnavailable] = useState(false)
  const mark = name.split(/\s+/).filter(word => /\p{L}/u.test(word)).slice(0, 2).map(word => word[0]).join('')
  return (
    <div className="store-identity">
      <span className="store-logo" aria-hidden="true">
        {icon && !unavailable ? <img src={icon} alt="" onError={() => setUnavailable(true)} /> : mark}
      </span>
      <div className="store-name">
        {eyebrow ? <p className="store-eyebrow">{eyebrow}</p> : null}
        <Heading id={headingId} tabIndex={Heading === 'h1' && headingId ? -1 : undefined}>{name}</Heading>
        {description ? <p className="store-description" lang={descriptionLanguage}>{description}</p> : null}
      </div>
    </div>
  )
}

export function StoreHero({ actions, ...identity }: IdentityProps & { actions: ReactNode }) {
  return (
    <header className="store-hero">
      <StoreIdentity {...identity} />
      <div className="store-actions">{actions}</div>
    </header>
  )
}

export function StoreCatalogCard({ identity, description, descriptionLanguage, badges, actions }: {
  identity: IdentityProps
  description: ReactNode
  descriptionLanguage?: string
  badges?: ReactNode
  actions: ReactNode
}) {
  return (
    <Card label={identity.name} flush className="store-card">
      <div className="store-card-layout">
        <StoreIdentity {...identity} />
        {description ? <p className="store-card-description" lang={descriptionLanguage}>{description}</p> : null}
        {badges ? <div className="store-badges">{badges}</div> : null}
        <div className="store-card-actions store-actions">{actions}</div>
      </div>
    </Card>
  )
}

export function StoreMediaFrame({ children, ...props }: ComponentProps<'div'>) {
  return <div {...props} className={`store-media-frame ${props.className ?? ''}`.trim()}>{children}</div>
}

type MediaLabels = {
  title?: string
  region: string
  choose: string
  screenshot: (index: number) => string
  screenshotAlt: (index: number) => string
  demo: string
  play: string
  previous: string
  next: string
  unavailable: string
  fullImage?: string
}

export function StoreMediaGallery({ name, screenshots, video, labels, note }: {
  name: string
  screenshots: readonly string[]
  video?: string | null
  labels: MediaLabels
  note?: ReactNode
}) {
  const [index, setIndex] = useState(0)
  const [failed, setFailed] = useState<string | null>(null)
  const pointer = useRef<{ id: number; x: number; y: number } | null>(null)
  const thumbs = useRef<(HTMLButtonElement | null)[]>([])
  const count = screenshots.length + Number(Boolean(video))
  if (!count) return null
  const selected = Math.min(index, count - 1)
  const shot = screenshots[selected]
  const move = (delta: number) => setIndex((selected + delta + count) % count)
  const title = shot ? labels.screenshot(selected) : labels.demo
  const source = shot || video
  return (
    <section className="store-media" aria-label={labels.title}>
      {labels.title ? (
        <div className="store-media-heading">
          <h2>{labels.title}</h2>
          {shot && labels.fullImage ? <StoreAction href={shot} newTab size="sm" variant="link">{labels.fullImage}</StoreAction> : null}
        </div>
      ) : null}
      <StoreMediaFrame
        role="region" aria-label={labels.region} tabIndex={0}
        onKeyDown={(event) => {
          if (count < 2 || (event.target instanceof HTMLElement && event.target.closest('video'))) return
          if (event.key === 'ArrowLeft' || event.key === 'ArrowRight') {
            event.preventDefault()
            move(event.key === 'ArrowRight' ? 1 : -1)
          }
        }}
        onPointerDown={(event) => {
          if (event.pointerType === 'touch' && !(event.target instanceof HTMLElement && event.target.closest('video'))) {
            pointer.current = { id: event.pointerId, x: event.clientX, y: event.clientY }
          }
        }}
        onPointerUp={(event) => {
          const down = pointer.current
          pointer.current = null
          if (!down || down.id !== event.pointerId || count < 2) return
          const dx = event.clientX - down.x
          const dy = event.clientY - down.y
          if (Math.abs(dx) >= 45 && Math.abs(dx) > Math.abs(dy) * 1.4) move(dx < 0 ? 1 : -1)
        }}
        onPointerCancel={() => { pointer.current = null }}
      >
        {failed === source ? (
          <p>{labels.unavailable}</p>
        ) : shot ? (
          <img key={shot} src={shot} alt={labels.screenshotAlt(selected)} draggable={false} onError={() => setFailed(shot)} />
        ) : video ? (
          <video key={video} src={video} poster={screenshots[0]} aria-label={`${name} · ${labels.demo}`}
            controls muted playsInline preload="metadata" onError={() => setFailed(video)} />
        ) : null}
      </StoreMediaFrame>
      {count > 1 ? (
        <div className="store-media-toolbar">
          <div className="store-thumbs" role="group" aria-label={labels.choose} onKeyDown={(event) => {
            if (event.key === 'ArrowLeft' || event.key === 'ArrowRight') {
              event.preventDefault()
              const next = (selected + (event.key === 'ArrowRight' ? 1 : -1) + count) % count
              setIndex(next)
              thumbs.current[next]?.focus()
            }
          }}>
            {screenshots.map((url, position) => (
              <StoreAction key={`${url}:${position}`} className="store-thumb" aria-label={labels.screenshot(position)}
                aria-pressed={selected === position} ref={node => { thumbs.current[position] = node }} onClick={() => setIndex(position)}>
                <img src={url} alt="" loading="lazy" />
              </StoreAction>
            ))}
            {video ? <StoreAction className="store-thumb store-video-thumb" aria-label={labels.demo}
              aria-pressed={selected === screenshots.length} ref={node => { thumbs.current[screenshots.length] = node }} onClick={() => setIndex(screenshots.length)}>
              <span className="store-play" aria-hidden="true" />{labels.play}
            </StoreAction> : null}
          </div>
          <div className="store-media-nav">
            <StoreAction aria-label={labels.previous} onClick={() => move(-1)}>←</StoreAction>
            <span className="store-media-position" role="status" aria-label={title}>{selected + 1} / {count}</span>
            <StoreAction aria-label={labels.next} onClick={() => move(1)}>→</StoreAction>
          </div>
        </div>
      ) : null}
      {note ? <p className="store-media-note">{note}</p> : null}
    </section>
  )
}
