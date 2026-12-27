import type { AiFault, AiNotice, AiTold } from '@/types/api'
import type { Translator } from '@/i18n'

export function toldWords(t: Translator, told: AiTold): string {
  switch (told.kind) {
    case 'hits':
      return t.plural('shell.ai.told.hits', told.count, { query: told.query })
    case 'photos':
      return t.plural('shell.ai.told.photos', told.count)
    case 'drawn':
      return t('shell.ai.told.drawn', { title: told.title })
    case 'cancelled':
      return t('shell.ai.told.cancelled')
    case 'not_allowed':
      return t('shell.ai.told.notAllowed')
    case 'not_understood':
      return t('shell.ai.told.notUnderstood')
    case 'failed':
      return t('shell.ai.told.failed')
  }
}

export function faultWords(t: Translator, fault: AiFault): string {
  return t(`shell.ai.fault.${fault}`)
}

export function noticeWords(t: Translator, notice: AiNotice): string {
  return notice === 'confirm_first' ? t('shell.ai.notice.confirmFirst') : t('shell.ai.notice.stepsUsedUp')
}
