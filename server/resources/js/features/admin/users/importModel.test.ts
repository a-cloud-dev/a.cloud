import { expect, test } from 'vitest'
import { resultCsv } from './importModel'

test('a name that a spreadsheet would run as a formula is defused', () => {
  const row = { username: 'bo', displayName: '=HYPERLINK("x")', email: '@cmd', created: true, generatedPassword: null, problems: [] }

  const written = resultCsv({ rows: [row] } as unknown as Parameters<typeof resultCsv>[0])

  expect(written.split('\n')[1]).toBe(`bo,"'=HYPERLINK(""x"")",'@cmd,created,`)
})
