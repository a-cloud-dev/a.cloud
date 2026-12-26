import { useState } from 'react'
import { router } from '@inertiajs/react'
import { identityApi } from '@/http/identity'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { getPasskey } from '@/ui/dom/passkey'

export function PasskeyLogin({ login }: { login: string }) {
  const t = useT()
  const [failed, setFailed] = useState(false)
  const start = async () => {
    try {
      const credential = await getPasskey(await identityApi.loginOptions({ login }))
      router.post('/login/passkey', credential)
    } catch {
      setFailed(true)
    }
  }
  return (
    <>
      <Button variant="outlined" block onClick={() => void start()}>
        {t('passkeys.login')}
      </Button>
      {failed ? (
        <p role="alert" className="mt-2 text-sm text-destructive">
          {t('passkeys.failed')}
        </p>
      ) : null}
    </>
  )
}
