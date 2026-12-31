import { deAudit } from './audit'
import { deAuditApps } from './auditApps'

export const de = { ...deAudit, ...deAuditApps }
