import { useState } from 'react'
import { useLocale } from '@/i18n'
import { Button } from '@/ui/Button'
import { CopyField } from '@/ui/CopyField'
import { FieldRow } from '@/ui/FieldRow'
import { PeopleField, type PersonEntry } from '@/ui/PeopleField'
import { TextareaField, TextField } from '@/ui/Fields'
import { Combobox, DateField, InlineInput, SearchField, Stepper, TimeField } from '@/ui/kit'
import { NameDemo } from '../InPlaceDemos'
import { Cell, Group, Wide } from './Cell'
import { FONTS } from './entries'

const PEOPLE_TEXTS = {
  remove: (name: string) => `Remove ${name}`,
  invalid: (name: string) => `${name}, not valid`,
  added: (name: string) => `Added ${name}`,
  removed: (name: string) => `Removed ${name}`,
  chosen: 'Chosen',
  suggestions: 'Suggestions',
}

export function Inputs() {
  const de = useLocale() === 'de'
  const [query, setQuery] = useState('')
  const [title, setTitle] = useState('Document title')
  const [description, setDescription] = useState('')
  const [size, setSize] = useState(11)
  const [family, setFamily] = useState('sans')
  const [day, setDay] = useState<string | null>('2026-12-16')
  const [minutes, setMinutes] = useState(570)
  const [people, setPeople] = useState<PersonEntry[]>([{ id: '1', title: 'Ada Admin', description: 'ada@example.org' }])
  return (
    <Group title="Inputs">
      <Cell title="Text fields">
        <Wide><TextField label="Name" defaultValue="Website relaunch" helper="Everyone in the project sees this name" /></Wide>
        <Wide><TextField label="Address" defaultValue="no-at-sign" error="Enter a valid address" /></Wide>
        <Wide><TextField label="Password" type="password" defaultValue="longer than ten" /></Wide>
        <Wide><TextField label="Owner" defaultValue="Ada Admin" disabled /></Wide>
      </Cell>
      <Cell title="Text area">
        <Wide><TextareaField label="Description" rows={3} defaultValue="What this project is about." /></Wide>
      </Cell>
      <Cell title="Field with action">
        <Wide><FieldRow action={<Button variant="filled">Add</Button>}><TextField label="Name" helper="The button stays on the line of the field" /></FieldRow></Wide>
      </Cell>
      <Cell title="Search field">
        <Wide><SearchField label="Search" placeholder="Search files" clearLabel="Clear" value={query} onChange={setQuery} onClear={() => setQuery('')} /></Wide>
      </Cell>
      <Cell title="Date and time">
        <Wide><DateField locale={de ? 'de' : 'en'} label={de ? 'Datum' : 'Date'} openLabel={de ? 'Kalender öffnen' : 'Open calendar'} value={day} onChange={setDay} /></Wide>
        <Wide><TimeField label={de ? 'Zeit' : 'Time'} value={minutes} onChange={setMinutes} /></Wide>
      </Cell>
      <Cell title="Number and choice">
        <Stepper label="Font size" value={size} decreaseLabel="Smaller" increaseLabel="Larger" onChange={setSize} />
        <Combobox label="Font" value={family} onChange={setFamily} options={FONTS} />
      </Cell>
      <Cell title="Inline inputs">
        <Wide><InlineInput label="Title" variant="title" height={36} width="100%" value={title} onChange={(event) => setTitle(event.target.value)} /></Wide>
        <Wide><InlineInput label="Find" placeholder="Find" variant="outlined" width="100%" /></Wide>
        <Wide><InlineInput label="Description" variant="filled" multiline height={80} width="100%" placeholder="Description" value={description} onChange={(event) => setDescription(event.target.value)} /></Wide>
      </Cell>
      <Cell title="Chips in a field">
        <Wide><PeopleField label="Guests" value={people} onChange={setPeople} texts={PEOPLE_TEXTS} /></Wide>
      </Cell>
      <Cell title="Copy field">
        <Wide><CopyField label="Link" value="https://cloud.example.org/s/Xk29" copyLabel="Copy" copiedLabel="Copied" failedLabel="Copying failed" /></Wide>
      </Cell>
      <Cell title="Name in place">
        <NameDemo />
      </Cell>
    </Group>
  )
}
