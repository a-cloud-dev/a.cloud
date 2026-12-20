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
    {
      ...catalogApp('wiki', 'Wiki', 'knowledge', 'Build a shared knowledge base with pages, comments and version history.', 'wiki.webp'),
      descriptions: {
        en: 'Bring guides, team decisions and project notes into one knowledge base. Organize content in spaces, write together and find earlier versions without leaving the workspace.',
        de: 'Sammle Anleitungen, Entscheidungen und Projektnotizen an einem Ort. Organisiere Inhalte in Bereichen, schreibe gemeinsam an Seiten und rufe frühere Versionen direkt im Workspace auf.',
      },
      changelog: [{
        version: '1.0.0', date: null,
        entries: {
          en: ['Organize shared knowledge in spaces with collaborative pages.', 'Find previous versions and discuss changes in comments.'],
          de: ['Organisiere Wissen in Bereichen mit gemeinsam bearbeiteten Seiten.', 'Rufe frühere Versionen auf und bespreche Änderungen in Kommentaren.'],
        },
      }],
      screenshots: ['/suite-plugins/wiki/docs/wiki.webp', '/suite-plugins/wiki/docs/editor.webp', '/suite-plugins/wiki/docs/search.webp'],
    },
    {
      ...catalogApp('projects', 'Projects', 'engineering', 'Plan work and follow it from backlog to delivery.', 'board.webp'),
      descriptions: {
        en: 'Plan work and follow it from backlog to delivery. Keep issues, sprint boards, roadmaps and reports together. Open a card from the board to see what is next and who owns it.',
        de: 'Plane Aufgaben und verfolge sie vom Backlog bis zum Abschluss. Tickets, Sprint-Boards, Roadmaps und Berichte bleiben zusammen. Öffne eine Karte im Board, um den nächsten Schritt und die zuständige Person zu sehen.',
      },
      changelog: [{
        version: '1.0.0', date: null,
        entries: {
          en: ['Plan issues on a board and organize work in sprints.', 'Follow schedules in roadmaps and review progress in reports.'],
          de: ['Plane Tickets im Board und bündele die Arbeit in Sprints.', 'Verfolge Termine in Roadmaps und den Fortschritt in Berichten.'],
        },
      }],
      screenshots: ['/suite-plugins/projects/docs/board.webp', '/suite-plugins/projects/docs/backlog.webp', '/suite-plugins/projects/docs/roadmap.webp'],
    },
  ],
  installed: [drive],
  registries: [],
  currentZone: { id: 'public', label: 'Public', rank: 0 },
  zones: [],
}
