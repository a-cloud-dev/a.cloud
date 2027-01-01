import { deAudit } from './audit'
import { deAuditApps } from './auditApps'
import { deAuditInApps } from './auditInApps'

export const de = { ...deAudit, ...deAuditApps, ...deAuditInApps }
