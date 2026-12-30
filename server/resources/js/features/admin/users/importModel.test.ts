import { expect, test } from 'vitest'
import { resultCsv } from './importModel'

test('a name that a spreadsheet would run as a formula is defused', () => {
  const row = { line: 1, username: 'bo', displayName: '=HYPERLINK("x")', email: '@cmd', title: '', department: '', groups: [], quotaBytes: null, created: true, generatedPassword: null, problems: [] }

  const written = resultCsv({ rows: [row], created: 1 })

  expect(written.split('\n')[1]).toBe(`bo,"'=HYPERLINK(""x"")",'@cmd,,,created,`)
})
