import { useId, useState } from 'react'
import { useT } from '@/i18n'
import { GlobeIcon, LockIcon } from 'lucide-react'
import { Button } from '../Button'
import { cn } from '../cn'
import { Switch, TextField } from '../Fields'
import { Icon } from '../Icon'
import { DateField } from '../kit/DateField'
import { Select } from '../kit/Select'
import type { AccessLink, AccessLinkChange } from './types'

type Props = { link: AccessLink; onChange: (change: AccessLinkChange) => void }

const OPEN = 'open'
const CLOSED = 'closed'

function PasswordForm({ label, action, autoFocus, onPassword }: { label: string; action: string; autoFocus: boolean; onPassword: (password: string) => void }) {
  return (
    <form
      className="grid grid-cols-[minmax(0,1fr)_auto] items-end gap-2"
      onSubmit={(event) => {
        event.preventDefault()
        const value = new FormData(event.currentTarget).get('password')
        if (typeof value !== 'string' || value.length === 0) return
        event.currentTarget.reset()
        onPassword(value)
      }}
    >
      <TextField name="password" type="password" label={label} autoComplete="new-password" autoFocus={autoFocus} />
      <Button type="submit" variant="tonal">
        {action}
      </Button>
    </form>
  )
}

function Reason({ children }: { children: string }) {
  return <p className="text-xs text-muted-foreground">{children}</p>
}

function ExpiryReason({ days }: { days: number | null | undefined }) {
  const t = useT()
  return days ? <Reason>{t.plural('share.linkExpiry', days)}</Reason> : null
}

function NewLink({ link, onChange }: Props) {
  const t = useT()
  return (
    <div className="mt-3 grid gap-2">
      <Reason>{t('share.linkNeedsPassword')}</Reason>
      <ExpiryReason days={link.rules?.expiryDays} />
      <PasswordForm label={t('share.newPassword')} action={t('share.createLink')} autoFocus onPassword={(password) => onChange({ kind: 'open', isOpen: true, password })} />
    </div>
  )
}

function LinkSettings({ link, onChange }: Props) {
  const t = useT()
  const [editing, setEditing] = useState(false)
  const isRequired = link.rules?.passwordRequired === true
  const toggle = (on: boolean) => {
    setEditing(on)
    if (!on && link.hasPassword) onChange({ kind: 'password', password: null })
  }
  return (
    <div className="mt-3 grid gap-3">
      <div className="grid gap-1">
        <DateField label={t('share.expires')} openLabel={t('share.pickDate')} value={link.expires} min={link.earliest} onChange={(expires) => onChange({ kind: 'expires', expires })} />
        <ExpiryReason days={link.rules?.expiryDays} />
      </div>
      <div className="flex items-center gap-3">
        <Icon icon={LockIcon} size={20} />
        <span className="flex-1 text-sm">{t('share.passwordProtect')}</span>
        <Switch checked={link.hasPassword || editing || isRequired} disabled={isRequired} label={t('share.passwordProtect')} onChange={toggle} />
      </div>
      {isRequired ? <Reason>{t('share.linkNeedsPassword')}</Reason> : null}
      {editing || link.hasPassword || isRequired ? (
        <PasswordForm
          label={link.hasPassword ? t('share.passwordChange') : t('share.newPassword')}
          action={t('common.save')}
          autoFocus={editing}
          onPassword={(password) => {
            setEditing(false)
            onChange({ kind: 'password', password })
          }}
        />
      ) : null}
    </div>
  )
}

export function LinkAccess(props: Props) {
  const { link, onChange } = props
  const t = useT()
  const title = useId()
  const [asking, setAsking] = useState(false)
  const choose = (isOpen: boolean) => {
    const needsPassword = isOpen && !link.isOpen && link.rules?.passwordRequired === true
    setAsking(needsPassword)
    if (!needsPassword && isOpen !== link.isOpen) onChange({ kind: 'open', isOpen })
  }
  return (
    <section aria-labelledby={title}>
      <h3 id={title} className="text-sm font-semibold">
        {t('share.generalAccess')}
      </h3>
      <div className="mt-2 flex items-center gap-3">
        <span className={cn('inline-flex size-8 shrink-0 items-center justify-center rounded-full', link.isOpen ? 'bg-selected text-selected-foreground' : 'bg-muted text-muted-foreground')}>
          <Icon icon={link.isOpen ? GlobeIcon : LockIcon} size={18} />
        </span>
        <div>
          <Select
            label={t('share.generalAccess')}
            value={link.isOpen || asking ? OPEN : CLOSED}
            onChange={(next) => choose(next === OPEN)}
            options={[
              { value: CLOSED, label: t('share.restricted'), text: t('share.restricted') },
              { value: OPEN, label: t('share.anyoneWithLink'), text: t('share.anyoneWithLink') },
            ]}
          />
          <p className="text-xs text-muted-foreground">{t(link.isOpen ? 'share.anyoneHint' : asking ? 'share.linkPending' : 'share.restrictedHint')}</p>
        </div>
      </div>
      {link.isOpen ? <LinkSettings {...props} /> : asking ? <NewLink {...props} /> : null}
    </section>
  )
}
