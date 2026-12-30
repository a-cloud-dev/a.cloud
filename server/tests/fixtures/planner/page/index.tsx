import { Begin, BegunFiles, Button, DateField, definePlugin, Form, List, ListItem, Page, Text, TextField, useBegun, useEffect, useForm, useState, useVisit } from '@a-cloud/ui'
import { get, post, type Event } from './generated.ts'

function Events({ events = [] }: { events?: Event[] }) {
  return (
    <Page title="Events">
      <Button to="/new" variant="filled">Plan</Button>
      <List label="Events" empty="No events yet">
        {events.map((event) => <ListItem key={event.id} title={event.title} to={`/${event.id}`} />)}
      </List>
    </Page>
  )
}

function New() {
  const begun = useBegun('event')
  const [files, setFiles] = useState(begun?.files ?? [])
  const day = begun?.from ? ('day' in begun.from ? begun.from.day : begun.from.at.slice(0, 10)) : ''
  const form = useForm({ title: begun?.title ?? '', text: begun?.text ?? '', day, people: begun?.people?.join(', ') ?? '', about: begun?.about?.title ?? '', about_to: begun?.about?.to ?? '', file: files[0]?.id ?? null })
  const remove = () => {
    setFiles([])
    form.setData({ file: null })
  }
  return (
    <Page title="New event" unsaved={form.data.title !== (begun?.title ?? '')}>
      <Form error={form.error} onSubmit={() => form.post(post('/'))}>
        <TextField label="Title" {...form.field('title')} />
        <DateField label="Day" {...form.field('day')} />
        <TextField label="People" {...form.field('people')} />
        <TextField multiline label="Description" {...form.field('text')} />
        {form.data.about ? <Text>{`About: ${form.data.about}`}</Text> : null}
        <BegunFiles files={files} onRemove={remove} />
        <Button type="submit" variant="filled" disabled={form.processing}>Save</Button>
      </Form>
      <Button to={`/new?q=${encodeURIComponent(form.data.title)}`} variant="text">Look for this title</Button>
      <Button to={`/?q=${encodeURIComponent(form.data.title)}`} variant="text">Leave for the list</Button>
    </Page>
  )
}

const Tidy = () => <Page title="Tidied" />

function Hasty() {
  const visit = useVisit()
  useEffect(() => void visit('get', get('/hasty/on')), [])
  return <Page title="One moment" />
}

function HastyOn() {
  const visit = useVisit()
  const [said, say] = useState('')
  const store = async () => {
    const errors = await visit('post', post('/'), { title: 'Hasty', text: '', day: '2027-01-14', people: '', about: '', about_to: '', file: null })
    if (Object.keys(errors).length > 0) say('Nothing was stored')
  }
  useEffect(() => void store(), [])
  return (
    <Page title="Hasty task">
      <Text>{said}</Text>
      <Button onPress={() => void store()}>Save</Button>
    </Page>
  )
}

function One({ event, linked }: { event?: Event; linked?: string | null }) {
  if (!event) return null
  return (
    <Page title={event.title}>
      <Text>{event.day}</Text>
      <Text>{event.people}</Text>
      {event.about_to ? <Button to={event.about_to}>{event.about}</Button> : null}
      {linked ? <Text>{`File: ${linked}`}</Text> : null}
      <Begin label="Begin with this event" with={{ title: event.title, text: event.text }} />
    </Page>
  )
}

definePlugin({ views: { Events, New, Hasty, Tidy, HastyOn, One } })
