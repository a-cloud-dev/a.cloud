import { Button, definePlugin, Form, List, ListItem, Page, TextField, useForm, useT } from '@a-cloud/ui'

type Note = { id: number; title: string }

function Notes({ notes }: { notes: Note[] }) {
  const t = useT()
  const form = useForm({ title: '' })
  return (
    <Page title={t('notes')}>
      <Form onSubmit={() => form.post('/', { onSuccess: form.reset })}>
        <TextField label={t('title')} {...form.field('title')} />
        <Button type="submit" variant="filled" disabled={form.processing}>{t('add')}</Button>
      </Form>
      <List empty={t('empty')}>
        {notes.map((note) => <ListItem key={note.id} title={note.title} to={`/${note.id}`} />)}
      </List>
    </Page>
  )
}

definePlugin({ views: { Notes }, messages: { en: { notes: 'Notes', title: 'Title', add: 'Add', empty: 'No notes' } } })
