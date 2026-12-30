import type { LinkRules } from '@/types/api'
import { httpApi } from '@/http/client'
import { useAsyncResult } from '@/ui/hooks/useAsyncResult'

export function useLinkRules(): LinkRules | null {
  return useAsyncResult<LinkRules | null>('link-rules', (_, signal) => httpApi.shareRules(signal), null, 0)
}
