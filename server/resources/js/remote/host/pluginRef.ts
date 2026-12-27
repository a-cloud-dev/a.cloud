import type { PageManifest } from '@a-cloud/ui/manifest'

type Told = Omit<PageManifest, 'name' | 'nav'> & { name: string; nav: (Omit<PageManifest['nav'][number], 'label'> & { label: string })[] }

export type PluginRef = Told & { id: string; bundle: string; digest: string; logo?: string | null; assets?: string | null; development?: string | null }
