import { call } from '@/http/client'
import type { OutgoingServerView, OutgoingTestView, SaveOutgoingServerRequest } from '@/types/api'

export const sendingApi = {
  save: (body: SaveOutgoingServerRequest) => call<OutgoingServerView>('put', '/admin/sending', body),
  remove: () => call<void>('delete', '/admin/sending'),
  test: (to: string) => call<OutgoingTestView>('post', '/admin/sending/test', { to: to.trim() }),
}
