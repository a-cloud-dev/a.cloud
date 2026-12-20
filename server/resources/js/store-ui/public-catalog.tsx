import { flushSync } from 'react-dom'
import { createRoot, type Root } from 'react-dom/client'
import type { MouseEventHandler, ReactNode } from 'react'
import { StoreAction, StoreBadge, StoreCatalogCard, StoreHero, StoreMediaGallery } from './StorePresentation'

type PublicEntry = {
  id: string
  name: string
  icon?: string | null
  category: string
  version: string
  screenshots: string[]
  video: string | null
  previewFromSource: boolean
  docsUrl: string
}

const mounts = new WeakMap<Element, Root>()
function mount(node: Element, view: ReactNode) {
  const root = mounts.get(node) ?? createRoot(node)
  mounts.set(node, root)
  flushSync(() => root.render(view))
}

export function clearView(node: Element) {
  mounts.get(node)?.unmount()
  mounts.delete(node)
}

type PresentedEntry = {
  entry: PublicEntry
  category: string
  description: string
  language: string
}

export function renderPublicCards(node: Element, items: (PresentedEntry & {
  href: string
  onNavigate: MouseEventHandler<HTMLAnchorElement>
})[]) {
  mount(node, items.map(({ entry, category, description, language, href, onNavigate }) => (
    <li key={entry.id}>
      <StoreCatalogCard
        identity={{ name: entry.name, icon: entry.icon, eyebrow: category }}
        description={description} descriptionLanguage={language}
        badges={<StoreBadge>{`v${entry.version}`}</StoreBadge>}
        actions={<StoreAction variant="ghost" href={href} onNavigate={onNavigate}
          data-extension={entry.id} aria-label={`View details for ${entry.name}`}>View details</StoreAction>}
      />
    </li>
  )))
}

export function renderPublicCategories(node: Element, items: { id: string; label: string }[], selected: string, change: (id: string) => void) {
  mount(node, <div className="store-category-controls">
    {items.map(item => <StoreAction key={item.id} aria-pressed={selected === item.id} onClick={() => change(item.id)}>{item.label}</StoreAction>)}
  </div>)
}

export function renderPublicHero(node: Element, { entry, category, description, language }: PresentedEntry) {
  mount(node, <StoreHero heading="h1" headingId="extension-title" name={entry.name} icon={entry.icon}
    eyebrow={category} description={description} descriptionLanguage={language}
    actions={
      <>
        <StoreAction href="../docs.html#extensions" data-store-primary="true">Installation guide ↗</StoreAction>
        <StoreAction href={entry.docsUrl}>View on GitHub ↗</StoreAction>
      </>
    } />)
}

export function renderPublicGallery(node: Element, entry: PublicEntry) {
  mount(node, <StoreMediaGallery name={entry.name} screenshots={entry.screenshots} video={entry.video}
    note={entry.previewFromSource ? 'Preview from the public source; it may differ from the registry release.' : undefined}
    labels={{
      title: 'Take a look',
      region: `${entry.name} gallery`,
      choose: 'Choose a preview',
      screenshot: index => `Screenshot ${index + 1}`,
      screenshotAlt: index => `${entry.name} · Screenshot ${index + 1}`,
      demo: 'Demo video',
      play: 'Demo',
      previous: 'Previous preview',
      next: 'Next preview',
      unavailable: 'This preview could not be loaded.',
      fullImage: 'Full-size image',
    }} />)
}
