import { useId, useState } from 'react'
import { GlobeIcon, LockIcon } from 'lucide-react'
import { Button } from '../Button'
import { cn } from '../cn'
import { Switch, TextField } from '../Fields'
import { Icon } from '../Icon'
import { DateField } from '../kit/DateField'
import type { DateLocale } from '../kit/dateText'
import { Select } from '../kit/Select'
import type { AccessLink, AccessLinkChange, AccessLinkLabels, AccessRole } from './types'

type Props = { link: AccessLink; labels: AccessLinkLabels; roleLabel: string; roles: readonly AccessRole[]; locale: DateLocale; onChange: (change: AccessLinkChange) => void }

const OPEN = 'open'
const CLOSED = 'closed'

function LinkSettings({ link, labels, roleLabel, roles, locale, onChange }: Props) {
  const [editing, setEditing] = useState(false)
  const toggle = (on: boolean) => {
    setEditing(on)
    if (!on && link.hasPassword) onChange({ kind: 'password', password: null })
  }
  return (
    <div className="mt-3 grid gap-3">
      <Select label={roleLabel} value={link.role} onChange={(role) => onChange({ kind: 'role', role })} options={roles.map((role) => ({ ...role, text: role.label }))} field />
      <DateField locale={locale} label={labels.expires} openLabel={labels.pickDate} value={link.expires} min={link.earliest} onChange={(expires) => onChange({ kind: 'expires', expires })} />
      <div className="flex items-center gap-3">
        <Icon icon={LockIcon} size={20} />
        <span className="flex-1 text-sm">{labels.protect}</span>
        <Switch checked={link.hasPassword || editing} label={labels.protect} onChange={toggle} />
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
          <TextField name="password" type="password" label={link.hasPassword ? labels.changePassword : labels.newPassword} autoComplete="new-password" autoFocus={editing} />
          <Button type="submit" variant="tonal">
            {labels.save}
          </Button>
        </form>
      ) : null}
    </div>
  )
}

export function LinkAccess(props: Props) {
  const { link, labels, onChange } = props
  const title = useId()
  return (
    <section aria-labelledby={title}>
      <h3 id={title} className="text-sm font-semibold">
        {labels.title}
      </h3>
      <div className="mt-2 flex items-center gap-3">
        <span className={cn('inline-flex size-8 shrink-0 items-center justify-center rounded-full', link.isOpen ? 'bg-selected text-selected-foreground' : 'bg-muted text-muted-foreground')}>
          <Icon icon={link.isOpen ? GlobeIcon : LockIcon} size={18} />
        </span>
        <div>
          <Select
            label={labels.title}
            value={link.isOpen ? OPEN : CLOSED}
            onChange={(next) => ((next === OPEN) === link.isOpen ? undefined : onChange({ kind: 'open', isOpen: next === OPEN }))}
            options={[
              { value: CLOSED, label: labels.closed, text: labels.closed },
              { value: OPEN, label: labels.open, text: labels.open },
            ]}
          />
          <p className="text-xs text-muted-foreground">{link.isOpen ? labels.openHint : labels.closedHint}</p>
        </div>
      </div>
      {link.isOpen ? <LinkSettings {...props} /> : null}
    </section>
  )
}
