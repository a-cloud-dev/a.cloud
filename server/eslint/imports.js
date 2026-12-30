export const HTTP_MESSAGE = 'Network access belongs in resources/js/http. Use Inertia visits, useHttp, or the helpers exported from http.'
export const shadcnOnly = { group: ['@/ui/shadcn/*', '@/ui/shadcn/**'], message: 'Apps never use the raw primitives. Import the finished component from @/ui; when one is missing, build it there for every app.' }
export const ROUTER_MESSAGE = 'No client router or query library. Pages get props from Inertia; changes are Inertia visits.'
export const ROUTERS = ['react-router', 'react-router-dom', '@tanstack/react-router', '@tanstack/router-core', 'wouter', '@remix-run/router', 'next/router', 'next/navigation', '@reach/router', 'navigo']
export const CACHES = ['@tanstack/react-query', 'react-query', 'swr', '@apollo/client', 'urql', '@urql/core', 'react-fetching-library']
export const HTTP_CLIENTS = ['axios', 'ky', 'got', 'superagent', 'ofetch', 'redaxios']
export const ROUTER_BANS = [...ROUTERS, ...CACHES].map((name) => ({ name, message: ROUTER_MESSAGE }))
const MUI_MESSAGE = 'Material UI and Emotion are removed. Use the components of @/ui and Tailwind classes.'
const REMOVED_MESSAGE = 'This component was merged into another one and deleted: Empty replaces EmptyHint, EmptyNote, EmptyState, Blank; Skeleton replaces Placeholder and Loading; SegmentedControl replaces Segmented; RadioList replaces RadioChoices; notify() from @/ui/dom/snackbar replaces Toast; useListKeys replaces listKeys; Tabs replaces PanelTabs; Card flush replaces TableCard; Section divided replaces ListSection; Popover replaces Floating and Surface; NameField replaces prompts for one name. See docs/ui.md.'
const REMOVED_PATHS = ['Toast', 'Segmented', 'EmptyHint', 'EmptyNote', 'EmptyState', 'Placeholder', 'Blank', 'PanelTabs', 'TableCard', 'ListSection', 'Floating', 'kit/Surface', 'hooks/prompt', 'hooks/listKeys', 'hooks/useAutoClose'].flatMap((name) => [`@/ui/${name}`, `**/ui/${name}`])
const PRIMITIVE_MESSAGE = 'Radix, cmdk and sonner are wrapped once in @/ui/shadcn and @/ui. Import those components instead.'
export const UI_BANS = [
  ...['radix-ui', 'cmdk', 'sonner', 'class-variance-authority'].map((name) => ({ name, message: PRIMITIVE_MESSAGE })),
]

export function patterns(extra) {
  return [
    { group: HTTP_CLIENTS.flatMap((name) => [name, `${name}/**`]), message: HTTP_MESSAGE },
    { group: [...ROUTERS, ...CACHES].map((name) => `${name}/**`), message: ROUTER_MESSAGE },
    { group: ['@mui', '@mui/**', '@emotion', '@emotion/**'], message: MUI_MESSAGE },
    { group: REMOVED_PATHS.filter((path) => !/theme/.test(path)), message: REMOVED_MESSAGE },
    ...extra,
  ]
}

export const upward = { group: ['../../*', '../../../*'], message: 'Do not climb out of your feature folder. Import other features through their index.ts with @/features/<name>.' }
export const deepFeature = {
  group: ['@/features/*/*', '@/features/*/**', '!@/features/*/light'],
  message: 'Import another feature only through its light.ts (@/features/<name>/light) or, where listed in BARREL_EDGES, its index.ts.',
}
export const BARREL_EDGES = {
  account: ['security', 'sso'],
  auth: ['sso'],
  files: ['beginning', 'share', 'upload', 'viewer'],
  public: ['viewer'],
  sessions: ['account'],
  sso: ['account'],
}
const barrelRegex = (allowed) => `^@/features/${allowed.length ? `(?!(${allowed.join('|')})$)` : ''}[a-z]+$`
export const barrelBan = (allowed) => ({
  regex: barrelRegex(allowed),
  message: 'A feature index.ts pulls in all its screens. Import the light.ts of another feature, or add the edge to BARREL_EDGES in eslint/imports.js with the reason it must load the whole feature.',
})
export const noBarrelsInShell = {
  regex: barrelRegex(['shell', 'upload']),
  message: 'apps and layouts load on every page. Import the light.ts of a feature, or lazy-load its index.ts with import().',
}
export const noPages = { group: ['@/pages/*', '@/pages/**', '@/layouts/*'], message: 'Features, ui, i18n and http never import pages or layouts. Dependencies point downwards.' }
export const noFeatures = { group: ['@/features/*', '@/features/**'], message: 'ui, i18n and http never import features. Dependencies point downwards.' }
export const noUi = { group: ['@/ui/*', '@/ui/**'], message: 'http and i18n must not import ui components.' }

export const suiteByHand = { group: ['@/layouts/SuiteLayout'], message: 'app.tsx draws every page in SuiteLayout. A page that needs none is listed there in STANDS_ALONE.' }
