import { ESLint } from 'eslint'
import { describe, expect, test } from 'vitest'
import { cwd, lint } from './lint.ts'

const TYPED_LINT_TIMEOUT_MS = 60_000

const feature = 'resources/js/features/files/Sample.tsx'
const hook = 'resources/js/ui/hooks/useSample.ts'

describe('comments', () => {
  test('are banned everywhere', async () => {
    expect(await lint('// why\nexport const a = 1\n', feature)).toEqual([expect.stringContaining('acloud/no-comments')])
    expect(await lint('/* block */\nexport const a = 1\n', hook)).toEqual([expect.stringContaining('acloud/no-comments')])
  })

  test('code without comments passes', async () => {
    expect(await lint('export const a = 1\n', feature)).toEqual([])
  })
})

describe('effects', () => {
  const code = "import { useEffect } from 'react'\nexport function A() {\n  useEffect(() => undefined, [])\n  return null\n}\n"

  test('are banned in features, pages, layouts and apps with the alternative in the message', async () => {
    for (const file of [feature, 'resources/js/pages/files/Sample.tsx', 'resources/js/layouts/Sample.tsx', 'resources/js/apps/Sample.tsx']) {
      const messages = await lint(code, file)
      expect(messages).toHaveLength(2)
      expect(messages.every((message) => message.includes('page props'))).toBe(true)
      expect(messages[0]).toContain('reset with `key`')
    }
  })

  test('layout and insertion effects and React.useEffect are caught too', async () => {
    expect(await lint("import { useLayoutEffect } from 'react'\nexport function A() {\n  useLayoutEffect(() => undefined)\n  return null\n}\n", feature)).toHaveLength(2)
    expect(await lint("import * as React from 'react'\nexport function A() {\n  React.useInsertionEffect(() => undefined)\n  return null\n}\n", feature)).toHaveLength(1)
  })

  test.each([hook, 'resources/js/ui/Sample.tsx', 'resources/js/remote/host/sample.tsx'])('are allowed beside their component in %s', async (file) => {
    expect(await lint(code, file)).toEqual([])
  })
})

describe('timers', () => {
  test.each(['setTimeout(() => undefined, 1)', 'setInterval(() => undefined, 1)', 'requestAnimationFrame(() => undefined)', 'queueMicrotask(() => undefined)'])(
    '%s is banned in features and in hooks',
    async (call) => {
      const code = `export function run() {\n  ${call}\n}\n`
      expect((await lint(code, feature))[0]).toContain('ui/timers.ts')
      expect((await lint(code, hook))[0]).toContain('ui/timers.ts')
    },
  )

  test('the timer module is the one place', async () => {
    expect(await lint('export function later(run: () => void) {\n  return setTimeout(run, 1)\n}\n', 'resources/js/ui/timers.ts')).toEqual([])
  })
})

describe('browser access', () => {
  test.each(['document.title', 'window.innerWidth', 'localStorage.length', 'navigator.language', 'matchMedia("(a)")'])('%s is banned in features', async (expression) => {
    const messages = await lint(`export const value = ${expression}\n`, feature)
    expect(messages[0]).toContain('resources/js/ui')
  })

  test('querySelector is banned in features, while ui and remote/host may use the DOM', async () => {
    const call = 'export function find(node: Element) {\n  return node.querySelector("a")\n}\n'
    expect((await lint(call, feature))[0]).toContain('resources/js/ui')
    for (const file of [hook, 'resources/js/ui/Sample.tsx', 'resources/js/remote/host/sample.tsx']) {
      expect(await lint('export const value = document.title\n', file)).toEqual([])
    }
  })

  test('network access belongs in http', async () => {
    const code = 'export async function load() {\n  return fetch("/x")\n}\n'
    expect((await lint(code, feature))[0]).toContain('resources/js/http')
    expect(await lint(code, 'resources/js/http/client.ts')).toEqual([])
    expect((await lint("import axios from 'axios'\nexport const a = axios\n", feature))[0]).toContain('resources/js/http')
  })
})

describe('forbidden libraries', () => {
  test.each(['@tanstack/react-router', '@tanstack/react-query', 'react-router-dom'])('%s cannot be imported', async (name) => {
    const messages = await lint(`import * as lib from '${name}'\nexport const a = lib\n`, feature)
    expect(messages.some((message) => message.includes('No client router or query library'))).toBe(true)
  })
})

describe('state discipline', () => {
  const header = "import { useState } from 'react'\n"

  test('copying a prop into state is banned', async () => {
    const messages = await lint(`${header}export function A({ name }: { name: string }) {\n  const [value] = useState(name)\n  return value\n}\n`, feature)
    expect(messages[0]).toContain('must not copy props')
    expect(messages[0]).toContain('key')
  })

  test('copying a field of props or page props is banned', async () => {
    expect(await lint(`${header}export function A(props: { name: string }) {\n  const [value] = useState(props.name)\n  return value\n}\n`, feature)).toHaveLength(1)
    expect(
      await lint(`${header}import { usePage } from '@inertiajs/react'\nexport function A() {\n  const { props } = usePage()\n  const [value] = useState(props.me)\n  return value\n}\n`, feature),
    ).toHaveLength(1)
    expect(await lint(`${header}export function A({ name }: { name: string }) {\n  const [value] = useState(() => name.trim())\n  return value\n}\n`, feature)).toHaveLength(1)
  })

  test('independent initial values are fine', async () => {
    expect(await lint(`${header}export function A() {\n  const [value] = useState('')\n  const [open] = useState(false)\n  return [value, open]\n}\n`, feature)).toEqual([])
  })

  test('a component may hold as many values as it needs', async () => {
    const code = `${header}export function A() {\n  const [a] = useState(1)\n  const [b] = useState(2)\n  const [c] = useState(3)\n  return [a, b, c]\n}\n`
    expect(await lint(code, feature)).toEqual([])
  })

  test('copying a prop stays banned in ui', async () => {
    const code = `${header}export function A({ name }: { name: string }) {\n  const [value] = useState(name)\n  return value\n}\n`
    expect((await lint(code, 'resources/js/ui/Sample.tsx'))[0]).toContain('must not copy props')
  })

  test('hooks may seed state from their arguments', async () => {
    expect(await lint(`${header}export function useSample(value: string) {\n  const [seen] = useState(value)\n  return seen\n}\n`, hook)).toEqual([])
  })
})

describe('memoisation', () => {
  test.each(['useMemo', 'useCallback'])('%s is banned', async (name) => {
    const messages = await lint(`import { ${name} } from 'react'\nexport function A() {\n  ${name}(() => 1, [])\n  return null\n}\n`, feature)
    expect(messages[0]).toContain('React Compiler')
  })
})

describe('type safety', () => {
  test('assertions, non null assertions and any are banned but as const is allowed', async () => {
    expect((await lint('export const a = JSON.parse("1") as number\n', feature))[0]).toContain('consistent-type-assertions')
    expect((await lint('export function f(x: string | null) {\n  return x!.length\n}\n', feature))[0]).toContain('no-non-null-assertion')
    expect((await lint('export const f = (x: any) => x\n', feature))[0]).toContain('no-explicit-any')
    expect(await lint('export const a = ["x"] as const\n', feature)).toEqual([])
  })

  test('switches over unions must be exhaustive', async () => {
    const typed = new ESLint({ cwd, ignore: false })
    const [result] = await typed.lintFiles(['eslint/fixtures/switch.ts'])
    expect(result?.messages.map((message) => message.ruleId)).toContain('@typescript-eslint/switch-exhaustiveness-check')
  }, TYPED_LINT_TIMEOUT_MS)
})

describe('import boundaries', () => {
  const share = "import { Thing } from '@/features/share/ShareDialog'\nexport const a = Thing\n"

  test('another feature is reached through its index only', async () => {
    expect((await lint(share, feature))[0]).toContain('index.ts')
    expect(await lint("import { Thing } from '@/features/share'\nexport const a = Thing\n", feature)).toEqual([])
  })

  test('a page names the file of its view and leaves the layout to app.tsx', async () => {
    const page = 'resources/js/pages/files/Folder.tsx'
    expect(await lint(share, page)).toEqual([])
    expect((await lint("import SuiteLayout from '@/layouts/SuiteLayout'\nexport const a = SuiteLayout\n", page))[0]).toContain('STANDS_ALONE')
  })

  test.each([feature, 'resources/js/pages/files/Folder.tsx'])('the title of the tab is set by Page: %s', async (file) => {
    expect((await lint("import { Head } from '@inertiajs/react'\nexport const a = Head\n", file))[0]).toContain('Pass tab')
  })

  test('features never import pages or layouts and ui never imports features', async () => {
    expect((await lint("import page from '@/pages/files/Folder'\nexport const a = page\n", feature))[0]).toContain('point downwards')
    expect((await lint("import { Thing } from '@/features/files'\nexport const a = Thing\n", 'resources/js/ui/Sample.tsx'))[0]).toContain('never import features')
  })

  test('ui may write its own texts but knows no server', async () => {
    expect(await lint("import { useT } from '@/i18n'\nexport const a = useT\n", 'resources/js/ui/Sample.tsx')).toEqual([])
    expect((await lint("import { send } from '@/http'\nexport const a = send\n", 'resources/js/ui/Sample.tsx'))[0]).toContain('knows no server')
  })

  test('a feature does not climb out of its folder', async () => {
    const messages = await lint("import { x } from '../../share/x'\nexport const a = x\n", 'resources/js/features/files/sub/Sample.ts')
    expect(messages[0]).toContain('index.ts')
  })
})

describe('file size', () => {
  test('files over 300 lines fail', async () => {
    const code = `${Array.from({ length: 302 }, (_, index) => `export const value${index} = ${index}`).join('\n')}\n`
    expect((await lint(code, 'resources/js/features/files/Big.ts')).some((message) => message.includes('max-lines'))).toBe(true)
  })
})

describe('raw form elements', () => {
  test.each([
    ['button', 'Button'],
    ['input', 'TextField'],
    ['select', 'Select'],
    ['textarea', 'InlineInput'],
    ['dialog', 'Dialog'],
  ])('<%s> is banned in features and the message names %s', async (tag, component) => {
    const messages = await lint(`export function A() {\n  return <${tag} />\n}\n`, feature)
    expect(messages).toHaveLength(1)
    expect(messages[0]).toContain(component)
  })

  test('ui adapters may use them', async () => {
    expect(await lint('export function A() {\n  return <button type="button" />\n}\n', 'resources/js/ui/Sample.tsx')).toEqual([])
  })
})

describe('tailwind in features', () => {
  test.each(['h-[13px]', 'bg-[#5e6ad2]', 'hover:rounded-[12px]', 'w-(--sidebar)'])('the arbitrary value %s is banned', async (name) => {
    const messages = await lint(`export function A() {\n  return <span className="flex ${name}" />\n}\n`, feature)
    expect(messages).toHaveLength(1)
    expect(messages[0]).toContain('No arbitrary Tailwind values')
  })

  test('theme tokens and state variants pass', async () => {
    expect(await lint('export function A() {\n  return <span className="h-control aria-[current=page]:bg-accent data-[state=open]:bg-accent text-signal-amber" />\n}\n', feature)).toEqual([])
  })

  test('Radix is only reached through ui', async () => {
    const messages = await lint("import { Dialog } from 'radix-ui'\nexport const A = Dialog\n", feature)
    expect(messages.join(' ')).toContain('@/ui/shadcn')
  })
})

describe('feature barrels', () => {
  const home = 'resources/js/features/home/Sample.tsx'
  const registry = 'resources/js/apps/registry.tsx'
  const restricted = 'no-restricted-imports'

  test('a feature may not import the index of another feature', async () => {
    expect(await lint("import { SessionsView } from '@/features/sessions'\nexport const a = SessionsView\n", home)).toEqual([expect.stringContaining(restricted)])
  })

  test('a feature may import the light entry of another feature', async () => {
    expect(await lint("import { ShareDialog } from '@/features/share/light'\nexport const a = ShareDialog\n", home)).toEqual([])
  })

  test('a feature may import the index of a listed edge', async () => {
    expect(await lint("import { ShareDialog } from '@/features/share'\nexport const a = ShareDialog\n", 'resources/js/features/files/Sample.tsx')).toEqual([])
  })

  test('apps and layouts may not import feature indexes except shell and upload', async () => {
    expect(await lint("import { FilesNav } from '@/features/files'\nexport const a = FilesNav\n", registry)).toEqual([expect.stringContaining(restricted)])
    expect(await lint("import { FilesNav } from '@/features/files/light'\nexport const a = FilesNav\n", registry)).toEqual([])
    expect(await lint("import { UploadCard } from '@/features/upload'\nexport const a = UploadCard\n", registry)).toEqual([])
  })
})

describe('controls', () => {
  test.each([
    ["import { Button } from '@/ui/Button'\nexport const A = () => <Button className=\"mt-5\">a</Button>\n", 'comes from its props'],
    ["import { PlusIcon } from 'lucide-react'\nimport { ToolbarButton } from '@/ui/kit'\nexport const A = () => <ToolbarButton label=\"a\" icon={<PlusIcon className=\"size-4\" />} />\n", 'icon={PlusIcon}'],
    ['export const A = () => <div className="[&_svg]:size-3" />\n', 'inside of another component'],
  ])('a feature cannot restyle them: %#', async (code, message) => {
    expect((await lint(code, feature)).some((entry) => entry.includes(message))).toBe(true)
  })

  test('props are fine', async () => {
    expect(await lint("import { PlusIcon } from 'lucide-react'\nimport { Button } from '@/ui/Button'\nexport const A = () => <Button tone=\"muted\" icon={PlusIcon}>a</Button>\n", feature)).toEqual([])
  })
})

describe('one component per job', () => {
  test.each(['@/ui/PanelTabs', '@/ui/TableCard', '@/ui/ListSection', '@/ui/Floating', '@/ui/kit/Surface', '@/ui/hooks/prompt'])('%s was merged and stays deleted', async (path) => {
    expect((await lint(`export * from '${path}'\n`, feature))[0]).toContain('NameField')
  })
})

describe('the words of ui', () => {
  const props = (name: string) => `import type { ReactNode } from 'react'\ntype Props = { ${name}: string }\nexport function A(props: Props): ReactNode {\n  return props.${name}\n}\n`

  test.each(['cancelLabel', 'closeLabel', 'todayLabel'])('%s is not handed in', async (name) => {
    expect(await lint(props(name), 'resources/js/ui/Sample.tsx')).toEqual([expect.stringContaining('says its own words')])
  })

  test('the word for what a button does here is', async () => {
    expect(await lint(props('confirmLabel'), 'resources/js/ui/Sample.tsx')).toEqual([])
  })
})

describe('dialogs', () => {
  const asks = "import { Dialog } from '@/ui/Dialog'\nexport const A = () => <Dialog title=\"a\" onClose={() => undefined}><form /></Dialog>\n"

  test('a dialog with fields is not built by hand', async () => {
    expect(await lint(asks, feature)).toEqual([expect.stringContaining('FormDialog')])
  })

  test('the invitation shows what the server answered and may', async () => {
    expect(await lint(asks, 'resources/js/features/admin/users/InviteDialog.tsx')).toEqual([])
  })
})

test('a feature does not keep the error of a call by hand', async () => {
  const code = "import { failureText } from '@/i18n/serverErrors'\nexport const a = failureText\n"
  expect(await lint(code, feature)).toEqual([expect.stringContaining('useRequest')])
})
