import { Button, definePlugin, Form, List, ListItem, Page, TextField, useForm, useT } from '@a-cloud/ui'
import { post, type NewNote, type Note } from './generated.ts'

function Notes({ notes = [] }: { notes?: Note[] }) {
  const t = useT()
  const form = useForm<Pick<NewNote, 'title'>>({ title: '' })
  return (
    <Page title={t('notes')}>
      <Form error={form.error} onSubmit={() => form.post(post('/'), { onSuccess: form.reset })}>
        <TextField label={t('title')} {...form.field('title')} />
        <Button type="submit" variant="filled" disabled={form.processing}>{t('add')}</Button>
      </Form>
      <List empty={t('empty')}>
        {notes.map((note) => <ListItem key={note.id} title={note.title} to={`/${note.id}`} />)}
      </List>
    </Page>
  )
}

function One({ note }: { note?: Note }) {
  return <Page title={note?.title ?? ''} />
}

definePlugin({
  views: { Notes, One },
  messages: {
    en: { notes: 'Notes', title: 'Title', add: 'Add', empty: 'No notes yet' },
    de: { notes: 'Notizen', title: 'Titel', add: 'Hinzufügen', empty: 'Noch keine Notizen' },
  },
})
