import { followNews } from '@/http/news'
import { notificationState } from '@/ui/hooks/browserNotifications'
import { useWhileMounted } from '@/ui/hooks/useWhileMounted'
import { later } from '@/ui/timers'

const alsoWhenHidden = () => notificationState() === 'granted'
const nothing = () => {}

export function useNews(listener: string, heard: (app: string | null) => void): void {
  useWhileMounted(() => (listener ? followNews(heard, { later, alsoWhenHidden }) : nothing), listener)
}
