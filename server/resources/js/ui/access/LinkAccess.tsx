import { useId, useState } from 'react'
import { useT } from '@/i18n'
import { GlobeIcon, LockIcon } from 'lucide-react'
import { Button } from '../Button'
import { cn } from '../cn'
import { Switch, TextField } from '../Fields'
import { Icon } from '../Icon'
import { DateField } from '../kit/DateField'
import type { DateLocale } from '../kit/dateText'
import { Select } from '../kit/Select'
import type { AccessLink, AccessLinkChange, AccessRole } from './types'

type Props = { link: AccessLink; roles: readonly AccessRole[]; locale: DateLocale; onChange: (change: AccessLinkChange) => void }

const OPEN = 'open'
const CLOSED = 'closed'

function LinkSettings({ link, roles, locale, onChange }: Props) {
  const t = useT()
  const [editing, setEditing] = useState(false)
  const toggle = (on: boolean) => {
    setEditing(on)
    if (!on && link.hasPassword) onChange({ kind: 'password', password: null })
  }
  return (
    <div className="mt-3 grid gap-3">
      <Select label={t('share.role')} value={link.role} onChange={(role) => onChange({ kind: 'role', role })} options={roles.map((role) => ({ ...role, text: role.label }))} field />
      <DateField locale={locale} label={t('share.expires')} openLabel={t('share.pickDate')} value={link.expires} min={link.earliest} onChange={(expires) => onChange({ kind: 'expires', expires })} />
      <div className="flex items-center gap-3">
        <Icon icon={LockIcon} size={20} />
        <span className="flex-1 text-sm">{t('share.passwordProtect')}</span>
        <Switch checked={link.hasPassword || editing} label={t('share.passwordProtect')} onChange={toggle} />
      </div>
      {editing || link.hasPassword ? (
        <form
          className="flex items-end gap-2"
          onSubmit={(event) => {
            event.preventDefault()
            const value = new FormData(event.currentTarget).get('password')
            if (typeof value !== 'string' || value.length === 0) return
            event.currentTarget.reset()
            setEditing(false)
            onChange({ kind: 'password', password: value })
          }}
        >
          <TextField name="password" type="password" label={link.hasPassword ? t('share.passwordChange') : t('share.newPassword')} autoComplete="new-password" autoFocus={editing} />
          <Button type="submit" variant="tonal">
            {t('common.save')}
          </Button>
        </form>
      ) : null}
    </div>
  )
}

export function LinkAccess(props: Props) {
  const { link, onChange } = props
  const t = useT()
  const title = useId()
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
            value={link.isOpen ? OPEN : CLOSED}
            onChange={(next) => ((next === OPEN) === link.isOpen ? undefined : onChange({ kind: 'open', isOpen: next === OPEN }))}
            options={[
              { value: CLOSED, label: t('share.restricted'), text: t('share.restricted') },
              { value: OPEN, label: t('share.anyoneWithLink'), text: t('share.anyoneWithLink') },
            ]}
          />
          <p className="text-xs text-muted-foreground">{link.isOpen ? t('share.anyoneHint') : t('share.restrictedHint')}</p>
        </div>
      </div>
      {link.isOpen ? <LinkSettings {...props} /> : null}
    </section>
  )
}
