import { CACHES, HTTP_CLIENTS, HTTP_MESSAGE, ROUTERS, ROUTER_MESSAGE } from './imports.js'

const EFFECT_MESSAGE =
  'Effects belong beside their component in resources/js/ui or resources/js/remote/host, to sync with a browser API. Use page props, compute during render, act in the event handler, or reset with `key`.'
const TIMER_MESSAGE =
  'Timers live in resources/js/ui/timers.ts only. The cause is usually a state or layout problem: use CSS transitions, transitionend or React state.'
const DOM_MESSAGE =
  'Direct browser access belongs in resources/js/ui, resources/js/remote/host or resources/js/http. Use the component or function that does it, or add one there.'

const nameSelectors = (names, message) => [
  { selector: `Identifier[name=/^(${names.join('|')})$/]:not(ImportSpecifier > Identifier, ObjectExpression > Property > Identifier.key, TSPropertySignature > Identifier.key)`, message },
  { selector: `ImportSpecifier[imported.name=/^(${names.join('|')})$/]`, message },
]
export const effectSelectors = nameSelectors(['useEffect', 'useLayoutEffect', 'useInsertionEffect'], EFFECT_MESSAGE)
export const timerSelectors = nameSelectors(['setTimeout', 'setInterval', 'requestAnimationFrame', 'requestIdleCallback', 'queueMicrotask'], TIMER_MESSAGE)
export const httpCallSelectors = [
  { selector: "CallExpression[callee.property.name='fetch']", message: HTTP_MESSAGE },
  { selector: "NewExpression[callee.property.name='XMLHttpRequest']", message: HTTP_MESSAGE },
]
export const memoSelectors = ['useMemo', 'useCallback'].map((name) => ({
  selector: `CallExpression[callee.name='${name}']`,
  message: `${name} is banned: the React Compiler memoizes automatically. Write plain code.`,
}))
export const stepSelectors = [
  {
    selector: "ConditionalExpression[test.right.value=/^Arrow/]:matches([consequent.value=1], [consequent.argument.value=1])",
    message: 'The step of an arrow key is vertical(event.key) or sideways(event.key) from @/ui/keys.',
  },
]
export const fingerSelectors = ["Literal[value='touchstart']", "JSXAttribute[name.name='onTouchStart']"].map((selector) => ({
  selector,
  message: 'What a finger holds and carries is useFingerDrag from @/ui/drag: the browser drag of the same element, told by the finger.',
}))
export const domSelectors = ['querySelector', 'querySelectorAll', 'getElementById', 'getElementsByClassName'].map((name) => ({
  selector: `CallExpression[callee.property.name='${name}']`,
  message: DOM_MESSAGE,
}))

export const domGlobals = ['document', 'window', 'localStorage', 'sessionStorage', 'navigator', 'matchMedia', 'location', 'history', 'getComputedStyle'].map(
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
export const arbitrarySelectors = ['Literal', 'TemplateElement'].map((node) => ({
  selector: node === 'Literal' ? `Literal[value=${ARBITRARY}]` : `TemplateElement[value.raw=${ARBITRARY}]`,
  message: 'No arbitrary Tailwind values in features. Use the theme tokens (h-control, h-row, w-sidebar, text-sm, rounded-md, bg-muted, text-signal-*); add a token to resources/css/tokens.css or a component to @/ui when something is missing.',
}))
export const rawSelectors = Object.entries(RAW_COMPONENTS).map(([name, use]) => ({
  selector: `JSXOpeningElement[name.name='${name}']`,
  message: `Do not write a raw <${name}>. Use ${use}.`,
}))
const SURFACE = String.raw`/(^|\s)rounded-(md|lg)(\s|$)/`
const FRAMED = String.raw`/(^|\s)border(\s|$)/`
export const surfaceSelectors = [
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
export const httpGlobals = ['fetch', 'XMLHttpRequest', 'WebSocket', 'EventSource'].map((name) => ({ name, message: HTTP_MESSAGE }))

const moduleRegex = (names) => `/^(${names.join('|').replaceAll('/', '\\x2F')})(\\x2F|$)/`
export const moduleSelectors = [
  [ROUTERS.concat(CACHES), ROUTER_MESSAGE],
  [HTTP_CLIENTS, HTTP_MESSAGE],
].map(([names, message]) => ({ selector: `ImportExpression[source.value=${moduleRegex(names)}]`, message }))

const ASKED_WORDS = '/^(?!(confirm|copied|copy|failed|hide|open|save)Label$)\\w+Label$/'
export const ownWordSelectors = [
  {
    selector: `TSPropertySignature[key.name=${ASKED_WORDS}]`,
    message: 'A component of ui says its own words with useT. Only a word that differs from place to place is a prop.',
  },
]

export const dialogSelectors = [
  {
    selector: "JSXElement[openingElement.name.name='Dialog'] JSXOpeningElement[name.name=/^(form|Form)$/]",
    message: 'A dialog that asks for fields and saves them is FormDialog from @/ui. It sends the visit, says errors at their fields and closes.',
  },
]

export const failureSelectors = [
  {
    selector: "ImportSpecifier[imported.name='failureText']",
    message: 'A call that shows its error in place is useRequest from @/http/useRequest (result, error, busy, run, reset). An error that only passes by is notifyFailure.',
  },
]

export const formSelectors = [
  {
    selector: "ImportDeclaration[source.value='@inertiajs/react'] > ImportSpecifier[imported.name='useForm']",
    message: 'Settings that are changed and saved in place are useSettingsForm from @/ui/hooks/useSettingsForm. Fields in a dialog are FormDialog.',
  },
]

const CONTROLS = '/^(Button|IconButton|IconLink|ToolbarButton|SplitAction)$/'

export const controlSelectors = [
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

export const appSyntax = [...effectSelectors, ...memoSelectors, ...stepSelectors, ...fingerSelectors, ...domSelectors, ...timerSelectors, ...httpCallSelectors, ...moduleSelectors]
