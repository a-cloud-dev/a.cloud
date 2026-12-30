import { tNow } from '@/i18n'
import { notifyError } from './snackbar'

export const late = <T>(load: () => Promise<T>, act: (loaded: T) => void): void =>
  void load().then(act, () => {
    notifyError(tNow('error.generic'))
  })
