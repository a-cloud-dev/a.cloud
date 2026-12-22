import { requestChannel } from '@/ui/hooks/request'

export const newFolder = requestChannel<{ parentId: number }>()
