import { createSignal } from 'solid-js'
import { errorMessage, put } from '~/api/client'
import { queryClient } from '~/api/queries'
import type { Piece, PieceKind, PieceText, Stage } from '~/api/types'
import { Button } from '~/components/ui/button'
import { Choice } from '~/components/ui/choice'
import { Dialog, DialogContent } from '~/components/ui/dialog'
import { Field, Input, Textarea } from '~/components/ui/field'
import { Select } from '~/components/ui/select'
import { kinds } from './kinds'

const stages: { value: Stage; label: string }[] = [
  { value: 'light', label: 'Light' },
  { value: 'dark', label: 'Dark' },
]

/** What a person can say better than the AI that cut the piece out. */
export function EditPiece(props: { piece: Piece; open: boolean; onOpenChange: (open: boolean) => void }) {
  return (
    <Dialog open={props.open} onOpenChange={props.onOpenChange}>
      <DialogContent title="Edit piece">
        <Form piece={props.piece} onSaved={() => props.onOpenChange(false)} />
      </DialogContent>
    </Dialog>
  )
}

function Form(props: { piece: Piece; onSaved: () => void }) {
  const [kind, setKind] = createSignal<PieceKind>(() => props.piece.kind)
  const [stage, setStage] = createSignal<Stage>(() => props.piece.stage)
  const [problem, setProblem] = createSignal('')
  const submit = async (event: SubmitEvent & { currentTarget: HTMLFormElement }) => {
    event.preventDefault()
    const form = new FormData(event.currentTarget)
    const text = (name: string) => String(form.get(name) ?? '')
    const input: PieceText = {
      name: text('name'),
      kind: kind(),
      tags: text('tags').split(','),
      summary: text('summary'),
      howTo: text('howTo'),
      stage: stage(),
    }
    setProblem('')
    try {
      await put(`/vardrobe/${props.piece.number}`, input)
      await queryClient.invalidateQueries({ queryKey: ['vardrobe'] })
      props.onSaved()
    } catch (error) {
      setProblem(errorMessage(error))
    }
  }
  return (
    <form class="grid gap-4 px-6 pb-6 pt-5" onSubmit={(event) => void submit(event)}>
      <Field label="Name">
        {({ id }) => (
          <Input
            id={id}
            name="name"
            required
            maxlength={60}
            defaultValue={props.piece.name}
            autocomplete="off"
          />
        )}
      </Field>
      <div class="grid gap-4 sm:grid-cols-2">
        <div>
          <p class="mb-1.5 text-sm font-medium">Section</p>
          <Select
            label="Section"
            class="h-10"
            value={kind()}
            options={kinds.map(({ kind, name }) => ({ value: kind, label: name }))}
            onChange={setKind}
          />
        </div>
        <div>
          <p class="mb-1.5 text-sm font-medium">Ground</p>
          <Choice label="Ground" value={stage()} options={stages} onChange={setStage} />
        </div>
      </div>
      <Field label="Tags" hint="With commas between them.">
        {({ id, describedBy }) => (
          <Input
            id={id}
            aria-describedby={describedBy}
            name="tags"
            defaultValue={props.piece.tags.join(', ')}
            autocomplete="off"
          />
        )}
      </Field>
      <Field label="What it is">
        {({ id }) => <Textarea id={id} name="summary" rows={3} defaultValue={props.piece.summary} />}
      </Field>
      <Field label="How to use it" error={problem()}>
        {({ id }) => (
          <Textarea
            id={id}
            name="howTo"
            rows={5}
            class="font-mono text-[0.8125rem]"
            defaultValue={props.piece.howTo}
          />
        )}
      </Field>
      <Button type="submit" class="justify-self-start">
        Save
      </Button>
    </form>
  )
}
