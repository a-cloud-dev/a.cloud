import js from '@eslint/js'
import css from '@eslint/css'
import tseslint from 'typescript-eslint'
import reactHooks from 'eslint-plugin-react-hooks'
import globals from 'globals'
import acloud from './eslint/acloud-plugin.js'
import {
  BARREL_EDGES,
  ROUTER_BANS,
  UI_BANS,
  barrelBan,
  deepFeature,
  noBarrelsInShell,
  noFeatures,
  noPages,
  noUi,
  patterns,
  shadcnOnly,
  suiteByHand,
  upward,
} from './eslint/imports.js'
import {
  appSyntax,
  arbitrarySelectors,
  controlSelectors,
  dialogSelectors,
  domGlobals,
  domSelectors,
  effectSelectors,
  failureSelectors,
  fingerSelectors,
  formSelectors,
  httpCallSelectors,
  httpGlobals,
  memoSelectors,
  moduleSelectors,
  ownWordSelectors,
  rawSelectors,
  stepSelectors,
  surfaceSelectors,
  timerSelectors,
} from './eslint/syntax.js'

const HOOKS_DIR = 'resources/js/ui/hooks/**'
const BROWSER_PARTS = ['resources/js/ui/**', 'resources/js/remote/host/**']
const TIMER_FILE = 'resources/js/ui/timers.ts'
const FINGER_FILE = 'resources/js/ui/drag.ts'
const DRAWN_WITHOUT_PAGE = ['pages/Error', 'features/auth/AuthLayout', 'features/files/FilesBrowser', 'features/public/PublicShare'].map((name) => `resources/js/${name}.tsx`)

const base = {
  rules: {
    'no-restricted-syntax': ['error', ...appSyntax],
    'no-restricted-globals': ['error', ...domGlobals, ...httpGlobals],
    'no-restricted-imports': ['error', { paths: ROUTER_BANS, patterns: patterns([deepFeature]) }],
  },
}

const ANSWERED_DIALOGS = ['resources/js/features/admin/managers/NewKeyDialog.tsx', 'resources/js/features/admin/users/InviteDialog.tsx', 'resources/js/features/security/ConfirmDialog.tsx']
const OWN_FORMS = ['account/PasswordCard', 'auth/SetupForm', 'sso/ProviderDialog', 'store/AppKeys'].map((name) => `resources/js/features/${name}.tsx`)

export default tseslint.config(
  { ignores: ['node_modules/**', 'resources/e2e-plugins/fixtures/**', 'resources/e2e-plugins/plugins/*.js', 'resources/js/remote/realm/launcher.js', 'resources/js/remote/surface/boot.js', 'resources/js/remote/surface/fit.js', 'resources/js/remote/surface/hold.js', 'resources/js/remote/surface/scroll.js', 'resources/js/remote/surface/store.js', 'resources/js/remote/surface/seal.js', 'resources/e2e-plugins/surface/**', 'public/**', 'target/**', 'gallery-dist/**', 'test-results/**', 'resources/js/types/api.ts', 'resources/js/ui/icons.generated.ts', 'eslint/fixtures/**', 'scripts/*.mjs'] },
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
    rules: { 'no-restricted-syntax': ['error', ...appSyntax, ...rawSelectors, ...arbitrarySelectors, ...surfaceSelectors, ...controlSelectors, ...dialogSelectors, ...failureSelectors, ...formSelectors] },
  },
  {
    files: OWN_FORMS,
    rules: { 'no-restricted-syntax': ['error', ...appSyntax, ...rawSelectors, ...arbitrarySelectors, ...surfaceSelectors, ...controlSelectors, ...dialogSelectors, ...failureSelectors] },
  },
  {
    files: ANSWERED_DIALOGS,
    rules: { 'no-restricted-syntax': ['error', ...appSyntax, ...rawSelectors, ...arbitrarySelectors, ...surfaceSelectors, ...controlSelectors, ...formSelectors] },
  },
  {
    files: ['resources/js/features/**', 'resources/js/pages/**', 'resources/js/layouts/**', 'resources/js/apps/**'],
    rules: { 'no-restricted-imports': ['error', { paths: [...ROUTER_BANS, ...UI_BANS], patterns: patterns([shadcnOnly, deepFeature, upward]) }] },
  },
  {
    files: ['resources/js/pages/**'],
    rules: { 'no-restricted-imports': ['error', { paths: [...ROUTER_BANS, ...UI_BANS], patterns: patterns([shadcnOnly, upward, suiteByHand]) }] },
  },
  {
    files: ['resources/js/features/**', 'resources/js/pages/**'],
    ignores: DRAWN_WITHOUT_PAGE,
    rules: { 'acloud/tab-title': 'error' },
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
      'no-restricted-syntax': ['error', ...memoSelectors, ...stepSelectors, ...fingerSelectors, ...timerSelectors, ...httpCallSelectors, ...moduleSelectors],
      'no-restricted-globals': ['error', ...httpGlobals],
    },
  },
  {
    files: ['resources/js/ui/**/*.tsx'],
    rules: { 'no-restricted-syntax': ['error', ...memoSelectors, ...stepSelectors, ...fingerSelectors, ...timerSelectors, ...httpCallSelectors, ...moduleSelectors, ...ownWordSelectors] },
  },
  {
    files: [FINGER_FILE],
    rules: { 'no-restricted-syntax': ['error', ...memoSelectors, ...stepSelectors, ...timerSelectors, ...httpCallSelectors, ...moduleSelectors] },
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
