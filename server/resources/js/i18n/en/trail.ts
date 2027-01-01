import { enAudit } from './audit'
import { enAuditApps } from './auditApps'
import { enAuditInApps } from './auditInApps'

export const en = { ...enAudit, ...enAuditApps, ...enAuditInApps }
