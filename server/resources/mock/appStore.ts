import type { PluginCatalogItemView, PluginStoreView } from '../js/types/api.ts'

function catalogApp(id: string, name: string, category: string, description: string, screenshot: string): PluginCatalogItemView {
  const root = `/suite-plugins/${id}`
  return {
    id, name, category, description, version: '1.0.0', runtime: 'builtin',
    iconUrl: `${root}/assets/icon.svg`, screenshots: [`${root}/docs/${screenshot}`],
    videoUrl: `${root}/docs/demo.mp4`, readmeUrl: `${root}/README.md`, homeUrl: `/${id}`,
    author: 'a-cloud-dev/plugins', registryId: null, minZone: 'public',
    dependsOn: [], scopes: [], httpHosts: [], installed: false, enabled: false, installedVersion: null,
    builtin: true, hasUpdate: false, status: 'disabled', lastError: null, configFields: [], slots: [],
  }
}

const drive = {
  ...catalogApp('files', 'Drive', 'core', 'Shared files, folders and documents', 'files.webp'),
  enabled: true, installed: true, installedVersion: '1.0.0',
  status: 'active' as const, homeUrl: '/files', author: 'a.cloud',
  iconUrl: null, screenshots: [], videoUrl: null, readmeUrl: null,
}

export const appStore: PluginStoreView = {
  catalog: [
    catalogApp('wiki', 'Wiki', 'knowledge', 'Spaces, collaborative pages, comments and version history', 'wiki.webp'),
    catalogApp('projects', 'Projects', 'engineering', 'Boards, sprints, roadmaps and reports', 'board.webp'),
  ],
  installed: [drive],
  registries: [],
  currentZone: { id: 'public', label: 'Public', rank: 0 },
  zones: [],
}
