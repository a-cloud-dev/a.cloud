import js from '@eslint/js'
import css from '@eslint/css'
import tseslint from 'typescript-eslint'
import reactHooks from 'eslint-plugin-react-hooks'
import globals from 'globals'
import acloud from './eslint/acloud-plugin.js'

const HOOKS_DIR = 'resources/js/ui/hooks/**'
const BROWSER_PARTS = ['resources/js/ui/**', 'resources/js/remote/host/**']
const TIMER_FILE = 'resources/js/ui/timers.ts'

const EFFECT_MESSAGE =
  'Effects belong beside their component in resources/js/ui or resources/js/remote/host, to sync with a browser API. Use page props, compute during render, act in the event handler, or reset with `key`.'
const TIMER_MESSAGE =
  'Timers live in resources/js/ui/timers.ts only. The cause is usually a state or layout problem: use CSS transitions, transitionend or React state.'
const DOM_MESSAGE =
  'Direct browser access belongs in resources/js/ui, resources/js/remote/host or resources/js/http. Use the component or function that does it, or add one there.'
const HTTP_MESSAGE = 'Network access belongs in resources/js/http. Use Inertia visits, useHttp, or the helpers exported from http.'

const nameSelectors = (names, message) => [
  { selector: `Identifier[name=/^(${names.join('|')})$/]:not(ImportSpecifier > Identifier, ObjectExpression > Property > Identifier.key, TSPropertySignature > Identifier.key)`, message },
  { selector: `ImportSpecifier[imported.name=/^(${names.join('|')})$/]`, message },
]
const effectSelectors = nameSelectors(['useEffect', 'useLayoutEffect', 'useInsertionEffect'], EFFECT_MESSAGE)
const timerSelectors = nameSelectors(['setTimeout', 'setInterval', 'requestAnimationFrame', 'requestIdleCallback', 'queueMicrotask'], TIMER_MESSAGE)
const httpCallSelectors = [
  { selector: "CallExpression[callee.property.name='fetch']", message: HTTP_MESSAGE },
  { selector: "NewExpression[callee.property.name='XMLHttpRequest']", message: HTTP_MESSAGE },
]
const memoSelectors = ['useMemo', 'useCallback'].map((name) => ({
  selector: `CallExpression[callee.name='${name}']`,
  message: `${name} is banned: the React Compiler memoizes automatically. Write plain code.`,
}))
const domSelectors = ['querySelector', 'querySelectorAll', 'getElementById', 'getElementsByClassName'].map((name) => ({
  selector: `CallExpression[callee.property.name='${name}']`,
  message: DOM_MESSAGE,
}))

const domGlobals = ['document', 'window', 'localStorage', 'sessionStorage', 'navigator', 'matchMedia', 'location', 'history', 'getComputedStyle'].map(
  (name) => ({ name, message: DOM_MESSAGE }),
)
const RAW_COMPONENTS = {
  button: 'Button, IconButton, ToolbarButton or Tip from @/ui',
  input: 'TextField, Checkbox, Switch, SearchField or InlineInput from @/ui',
  select: 'Select from @/ui/kit or SelectField from @/ui/Fields',
  textarea: 'InlineInput with multiline from @/ui/kit',
  dialog: 'Dialog from @/ui/Dialog',
}
const ARBITRARY = String.raw`/(^|[\s:'"\x60])(?!(aria|data|group|peer|has|not|in|supports)-)[a-z0-9]+(-[a-z0-9]+)*-[\[(][^\])]*[\])]/`
const arbitrarySelectors = ['Literal', 'TemplateElement'].map((node) => ({
  selector: node === 'Literal' ? `Literal[value=${ARBITRARY}]` : `TemplateElement[value.raw=${ARBITRARY}]`,
  message: 'No arbitrary Tailwind values in features. Use the theme tokens (h-control, h-row, w-sidebar, text-sm, rounded-md, bg-muted, text-signal-*); add a token to resources/css/tokens.css or a component to @/ui when something is missing.',
}))
const rawSelectors = Object.entries(RAW_COMPONENTS).map(([name, use]) => ({
  selector: `JSXOpeningElement[name.name='${name}']`,
  message: `Do not write a raw <${name}>. Use ${use}.`,
}))
const SURFACE = String.raw`/(^|\s)rounded-(md|lg)(\s|$)/`
const FRAMED = String.raw`/(^|\s)border(\s|$)/`
const surfaceSelectors = [
  {
    selector: `JSXAttribute[name.name='className'] Literal[value=${SURFACE}][value=${FRAMED}]`,
    message: 'Do not draw your own box in an app. Use Card, Section framed, List, Tile or Callout from @/ui, or add a component there.',
  },
  {
    selector: "JSXOpeningElement[name.name='h1']",
    message: 'The title of a page is drawn once, by Page or AppHeader from @/ui.',
  },
  {
    selector: "JSXOpeningElement[name.name=/^(table|thead|tbody)$/]",
    message: 'Use Table, TableHeader, TableBody, TableRow, TableHead and TableCell from @/ui/Table.',
  },
]
const shadcnOnly = { group: ['@/ui/shadcn/*', '@/ui/shadcn/**'], message: 'Apps never use the raw primitives. Import the finished component from @/ui; when one is missing, build it there for every app.' }
const httpGlobals = ['fetch', 'XMLHttpRequest', 'WebSocket', 'EventSource'].map((name) => ({ name, message: HTTP_MESSAGE }))

const ROUTER_MESSAGE = 'No client router or query library. Pages get props from Inertia; changes are Inertia visits.'
const ROUTERS = ['react-router', 'react-router-dom', '@tanstack/react-router', '@tanstack/router-core', 'wouter', '@remix-run/router', 'next/router', 'next/navigation', '@reach/router', 'navigo']
const CACHES = ['@tanstack/react-query', 'react-query', 'swr', '@apollo/client', 'urql', '@urql/core', 'react-fetching-library']
const HTTP_CLIENTS = ['axios', 'ky', 'got', 'superagent', 'ofetch', 'redaxios']
const ROUTER_BANS = [...ROUTERS, ...CACHES].map((name) => ({ name, message: ROUTER_MESSAGE }))
const moduleRegex = (names) => `/^(${names.join('|').replaceAll('/', '\\x2F')})(\\x2F|$)/`
const moduleSelectors = [
  [ROUTERS.concat(CACHES), ROUTER_MESSAGE],
  [HTTP_CLIENTS, HTTP_MESSAGE],
].map(([names, message]) => ({ selector: `ImportExpression[source.value=${moduleRegex(names)}]`, message }))

const MUI_MESSAGE = 'Material UI and Emotion are removed. Use the components of @/ui and Tailwind classes.'
const REMOVED_MESSAGE = 'This component was merged into another one and deleted: Empty replaces EmptyHint, EmptyNote, EmptyState, Blank; Skeleton replaces Placeholder and Loading; SegmentedControl replaces Segmented; RadioList replaces RadioChoices; notify() from @/ui/dom/snackbar replaces Toast; useListKeys replaces listKeys; Tabs replaces PanelTabs; Card flush replaces TableCard; Section divided replaces ListSection; Popover replaces Floating and Surface; NameField replaces prompts for one name. See docs/ui.md.'
const REMOVED_PATHS = ['Toast', 'Segmented', 'EmptyHint', 'EmptyNote', 'EmptyState', 'Placeholder', 'Blank', 'PanelTabs', 'TableCard', 'ListSection', 'Floating', 'kit/Surface', 'hooks/prompt', 'hooks/listKeys', 'hooks/useAutoClose'].flatMap((name) => [`@/ui/${name}`, `**/ui/${name}`])
const PRIMITIVE_MESSAGE = 'Radix, cmdk and sonner are wrapped once in @/ui/shadcn and @/ui. Import those components instead.'
const UI_BANS = [
  ...['radix-ui', 'cmdk', 'sonner', 'class-variance-authority'].map((name) => ({ name, message: PRIMITIVE_MESSAGE })),
]

function patterns(extra) {
  return [
    { group: HTTP_CLIENTS.flatMap((name) => [name, `${name}/**`]), message: HTTP_MESSAGE },
    { group: [...ROUTERS, ...CACHES].map((name) => `${name}/**`), message: ROUTER_MESSAGE },
    { group: ['@mui', '@mui/**', '@emotion', '@emotion/**'], message: MUI_MESSAGE },
    { group: REMOVED_PATHS.filter((path) => !/theme/.test(path)), message: REMOVED_MESSAGE },
    ...extra,
  ]
}

const upward = { group: ['../../*', '../../../*'], message: 'Do not climb out of your feature folder. Import other features through their index.ts with @/features/<name>.' }
const deepFeature = {
  group: ['@/features/*/*', '@/features/*/**', '!@/features/*/light'],
  message: 'Import another feature only through its light.ts (@/features/<name>/light) or, where listed in BARREL_EDGES, its index.ts.',
}
const BARREL_EDGES = {
  account: ['security', 'sso'],
  audit: ['admin'],
  auth: ['sso'],
  files: ['share', 'upload', 'viewer'],
  public: ['viewer'],
  security: ['account'],
  sessions: ['account'],
  sso: ['account', 'admin'],
}
const barrelRegex = (allowed) => `^@/features/${allowed.length ? `(?!(${allowed.join('|')})$)` : ''}[a-z]+$`
const barrelBan = (allowed) => ({
  regex: barrelRegex(allowed),
  message: 'A feature index.ts pulls in all its screens. Import the light.ts of another feature, or add the edge to BARREL_EDGES in eslint.config.js with the reason it must load the whole feature.',
})
const noBarrelsInShell = {
  regex: barrelRegex(['shell', 'upload']),
  message: 'apps and layouts load on every page. Import the light.ts of a feature, or lazy-load its index.ts with import().',
}
const noPages = { group: ['@/pages/*', '@/pages/**', '@/layouts/*'], message: 'Features, ui, i18n and http never import pages or layouts. Dependencies point downwards.' }
const noFeatures = { group: ['@/features/*', '@/features/**'], message: 'ui, i18n and http never import features. Dependencies point downwards.' }
const noUi = { group: ['@/ui/*', '@/ui/**'], message: 'http and i18n must not import ui components.' }

const CONTROLS = '/^(Button|IconButton|IconLink|ToolbarButton|SplitAction|MediaButton)$/'

const controlSelectors = [
  {
    selector: `JSXOpeningElement[name.name=${CONTROLS}] > JSXAttribute[name.name='className']`,
    message: 'The look of a button comes from its props (variant, tone, compact, large, block, square, wrap, flush). Place it with a parent element, or add a prop or component to @/ui.',
  },
  {
    selector: `JSXOpeningElement[name.name=${CONTROLS}] > JSXAttribute[name.name='icon'] > JSXExpressionContainer > JSXElement > JSXOpeningElement[name.name=/Icon$/]:has(JSXAttribute[name.name='className'])`,
    message: 'Pass the icon itself, icon={PlusIcon}. The button draws every icon in one size and stroke.',
  },
  ...['Literal[value=', 'TemplateElement[value.raw='].map((node) => ({
    selector: `JSXAttribute[name.name='className'] ${node}/\\[&/]`,
    message: 'Do not restyle the inside of another component. Add a prop to it in @/ui.',
  })),
]

const appSyntax = [...effectSelectors, ...memoSelectors, ...domSelectors, ...timerSelectors, ...httpCallSelectors, ...moduleSelectors]

const base = {
  rules: {
    'no-restricted-syntax': ['error', ...appSyntax],
    'no-restricted-globals': ['error', ...domGlobals, ...httpGlobals],
    'no-restricted-imports': ['error', { paths: ROUTER_BANS, patterns: patterns([deepFeature]) }],
  },
}

export default tseslint.config(
  { ignores: ['node_modules/**', 'resources/e2e-plugins/fixtures/**', 'resources/e2e-plugins/plugins/*.js', 'resources/js/remote/realm/launcher.js', 'resources/js/remote/surface/boot.js', 'resources/js/remote/surface/seal.js', 'resources/e2e-plugins/surface/**', 'public/**', 'target/**', 'gallery-dist/**', 'test-results/**', 'resources/js/types/api.ts', 'resources/js/ui/icons.generated.ts', 'eslint/fixtures/**', 'scripts/*.mjs'] },
  { linterOptions: { noInlineConfig: true, reportUnusedDisableDirectives: 'error' } },
  ...[js.configs.recommended, ...tseslint.configs.recommended].map((config) => ({ files: ['**/*.{js,mjs,cjs,ts,tsx,mts,cts}'], ...config })),
  {
    files: [
      'tests/fixtures/lighthouse/github-projects/assets/issue_sidebar.mjs',
      'tests/fixtures/lighthouse/paperless-ngx/assets/inspector.mjs',
    ],
    languageOptions: { globals: { self: 'readonly' } },
  },
  {
    files: ['**/*.css'],
    language: 'css/css',
    languageOptions: { tolerant: true },
    plugins: { css, acloud },
    rules: { 'acloud/no-comments': 'error' },
  },
  {
    files: ['resources/**/*.{ts,tsx}', 'scripts/**/*.ts', '*.ts', 'eslint/**/*.ts'],
    languageOptions: {
      globals: { ...globals.browser, ...globals.node },
      parserOptions: { projectService: true, tsconfigRootDir: import.meta.dirname },
    },
    plugins: { acloud },
    rules: {
      'acloud/no-comments': 'error',
      '@typescript-eslint/no-explicit-any': 'error',
      '@typescript-eslint/ban-ts-comment': ['error', { 'ts-check': true, 'ts-expect-error': true, 'ts-ignore': true, 'ts-nocheck': true }],
      '@typescript-eslint/no-non-null-assertion': 'error',
      '@typescript-eslint/consistent-type-assertions': ['error', { assertionStyle: 'never' }],
      '@typescript-eslint/no-unused-vars': ['error', { argsIgnorePattern: '^_', varsIgnorePattern: '^_' }],
      'max-lines': ['error', { max: 300, skipBlankLines: true }],
    },
  },
  {
    files: ['eslint/*.js', 'eslint.config.js'],
    languageOptions: { globals: globals.node },
    plugins: { acloud },
    rules: { 'acloud/no-comments': 'error' },
  },
  {
    files: ['resources/js/**/*.{ts,tsx}', 'eslint/fixtures/**/*.ts'],
    plugins: { 'react-hooks': reactHooks },
    rules: {
      ...reactHooks.configs.flat.recommended.rules,
      'react-hooks/rules-of-hooks': 'error',
      'react-hooks/exhaustive-deps': 'error',
      'react-hooks/set-state-in-effect': 'error',
      'react-hooks/incompatible-library': 'off',
      '@typescript-eslint/switch-exhaustiveness-check': ['error', { considerDefaultExhaustiveForUnions: false }],
      'acloud/state-discipline': 'error',
      ...base.rules,
    },
  },
  {
    files: ['resources/js/features/**/*.tsx', 'resources/js/pages/**/*.tsx', 'resources/js/layouts/**/*.tsx', 'resources/js/apps/**/*.tsx'],
    rules: { 'no-restricted-syntax': ['error', ...appSyntax, ...rawSelectors, ...arbitrarySelectors, ...surfaceSelectors, ...controlSelectors] },
  },
  {
    files: ['resources/js/features/**', 'resources/js/pages/**', 'resources/js/layouts/**', 'resources/js/apps/**'],
    rules: { 'no-restricted-imports': ['error', { paths: [...ROUTER_BANS, ...UI_BANS], patterns: patterns([shadcnOnly, deepFeature, upward]) }] },
  },
  {
    files: ['resources/js/features/**'],
    rules: { 'no-restricted-imports': ['error', { paths: [...ROUTER_BANS, ...UI_BANS], patterns: patterns([shadcnOnly, deepFeature, upward, noPages, barrelBan([])]) }] },
  },
  ...Object.entries(BARREL_EDGES).map(([name, allowed]) => ({
    files: [`resources/js/features/${name}/**`],
    rules: { 'no-restricted-imports': ['error', { paths: [...ROUTER_BANS, ...UI_BANS], patterns: patterns([shadcnOnly, deepFeature, upward, noPages, barrelBan(allowed)]) }] },
  })),
  {
    files: ['resources/js/apps/**', 'resources/js/layouts/**'],
    rules: { 'no-restricted-imports': ['error', { paths: [...ROUTER_BANS, ...UI_BANS], patterns: patterns([shadcnOnly, deepFeature, upward, noBarrelsInShell]) }] },
  },
  {
    files: ['resources/js/ui/**', 'resources/js/http/**'],
    rules: { 'no-restricted-imports': ['error', { paths: ROUTER_BANS, patterns: patterns([noFeatures, noPages, noUi]) }] },
  },
  {
    files: ['resources/js/ui/**'],
    rules: { 'no-restricted-imports': ['error', { paths: ROUTER_BANS, patterns: patterns([noFeatures, noPages, { group: ['@/http', '@/http/*'], message: 'ui draws what it is given and knows no server. Only i18n lies below it.' }]) }] },
  },
  {
    files: ['resources/js/i18n/**'],
    rules: { 'no-restricted-imports': ['error', { paths: ROUTER_BANS, patterns: patterns([noFeatures, noPages]) }] },
  },
  {
    files: BROWSER_PARTS,
    rules: {
      'no-restricted-syntax': ['error', ...memoSelectors, ...timerSelectors, ...httpCallSelectors, ...moduleSelectors],
      'no-restricted-globals': ['error', ...httpGlobals],
    },
  },
  {
    files: [HOOKS_DIR],
    rules: { 'acloud/state-discipline': ['error', { allowParamState: true }] },
  },
  {
    files: ['resources/js/http/**'],
    rules: {
      'no-restricted-syntax': ['error', ...effectSelectors, ...memoSelectors, ...timerSelectors, ...moduleSelectors],
      'no-restricted-globals': 'off',
    },
  },
  {
    files: ['resources/js/remote/realm/**'],
    rules: { 'no-restricted-globals': ['error', ...httpGlobals] },
  },
  {
    files: [TIMER_FILE],
    rules: {
      'no-restricted-syntax': ['error', ...effectSelectors, ...memoSelectors, ...domSelectors, ...httpCallSelectors, ...moduleSelectors],
      'no-restricted-globals': ['error', ...domGlobals, ...httpGlobals],
    },
  },
  {
    files: ['resources/js/**/*.test.ts', 'resources/js/test-utils.ts', 'eslint/*.test.ts'],
    rules: {
      'no-restricted-globals': ['error', ...httpGlobals.slice(0, 2)],
      'no-restricted-syntax': ['error', ...effectSelectors, ...httpCallSelectors, ...moduleSelectors],
      'max-lines': 'off',
    },
  },
  {
    files: ['resources/js/test-utils.ts'],
    rules: { 'no-restricted-syntax': ['error', ...effectSelectors, ...timerSelectors, ...httpCallSelectors, ...moduleSelectors] },
  },
  {
    files: ['resources/js/**/*.dom.test.tsx', 'resources/js/test-page.tsx', 'resources/mock/**', 'resources/e2e/**', 'resources/e2e-plugins/**', 'scripts/**', '*.ts', 'eslint/**/*.ts'],
    rules: {
      'no-restricted-globals': 'off',
      'no-restricted-syntax': 'off',
      'no-restricted-imports': 'off',
      'max-lines': ['error', { max: 300, skipBlankLines: true }],
      'acloud/state-discipline': 'off',
    },
  },
)
