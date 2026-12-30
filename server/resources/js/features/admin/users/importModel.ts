import type { ImportProblemView, ImportRowView, ImportUsersResult } from '@/types/api'
import type { Translator } from '@/i18n'

export function readyCount(rows: ImportRowView[]): number {
  return rows.filter((row) => row.problems.length === 0).length
}

function cell(typed: string): string {
  const value = /^[=+\-@\t\r]/.test(typed) ? `'${typed}` : typed
  return /[",\n]/.test(value) ? `"${value.replaceAll('"', '""')}"` : value
}

export function resultCsv(result: ImportUsersResult): string {
  const lines = result.rows.map((row) => [row.username, row.displayName, row.email ?? '', row.title, row.department, row.created ? 'created' : 'not created', row.generatedPassword ?? ''].map(cell).join(','))
  return ['username,displayName,email,title,department,result,generatedPassword', ...lines].join('\n')
}

export function problemText(t: Translator, problem: ImportProblemView): string {
  const detail = problem.detail
  switch (problem.code) {
    case 'invalid_username':
      return t('admin.import.problem.invalid_username', { detail })
    case 'exists':
      return t('admin.import.problem.exists', { detail })
    case 'duplicate':
      return t('admin.import.problem.duplicate', { detail })
    case 'invalid_email':
      return t('admin.import.problem.invalid_email', { detail })
    case 'invalid_password':
      return t('admin.import.problem.invalid_password')
    case 'unknown_group':
      return t('admin.import.problem.unknown_group', { detail })
    case 'too_long':
      return problem.field === 'department' ? t('admin.import.problem.long_department') : t('admin.import.problem.long_title')
    case 'invalid_quota':
      return t('admin.import.problem.invalid_quota', { detail })
    case 'failed':
      return t('admin.import.problem.failed', { detail })
    case 'not_tried':
      return t('admin.import.problem.not_tried', { detail })
    default:
      return t('admin.import.problem.rejected', { detail })
  }
}
