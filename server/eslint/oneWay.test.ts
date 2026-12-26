import { describe, expect, test } from 'vitest'
import { lint } from './lint.ts'

const feature = 'resources/js/features/files/Sample.tsx'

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

describe('settings', () => {
  const code = "import { useForm } from '@inertiajs/react'\nexport const a = useForm\n"

  test('are not saved by a form of their own', async () => {
    expect(await lint(code, feature)).toEqual([expect.stringContaining('useSettingsForm')])
  })

  test('a form with a secret may', async () => {
    expect(await lint(code, 'resources/js/features/account/PasswordCard.tsx')).toEqual([])
  })
})

describe('the step of an arrow key', () => {
  const step = "export const step = (key: string) => (key === 'ArrowDown' ? 1 : key === 'ArrowUp' ? -1 : 0)\n"

  test.each([feature, 'resources/js/ui/Sample.ts', 'resources/js/ui/Sample.tsx', 'resources/js/remote/host/Sample.tsx'])('is not written anew in %s', async (path) => {
    expect((await lint(step, path))[0]).toContain('vertical(event.key)')
  })

  test('another meaning of the key is free', async () => {
    expect(await lint("export const edge = (key: string, end: number) => (key === 'ArrowLeft' ? 0 : end)\n", 'resources/js/ui/Sample.ts')).toEqual([])
  })
})

test('a finger is not listened to by hand', async () => {
  const code = "export const A = () => <div onTouchStart={() => undefined} />\n"
  expect((await lint(code, 'resources/js/ui/Sample.tsx'))[0]).toContain('useFingerDrag')
})
