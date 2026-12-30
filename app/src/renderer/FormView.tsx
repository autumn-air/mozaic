import { useAtom } from "@effect/atom-react"
import { createContext, type KeyboardEvent, type ReactNode, useContext, useEffect, useId } from "react"
import { createPortal } from "react-dom"
import type { Action, ChoiceOption, Form, FormField } from "../generated/mozaic_ui.ts"
import { BUSY } from "./AskButton.tsx"
import { lookOf } from "./actionLook.tsx"
import { formDraftAtom } from "./atoms.ts"
import { segmented } from "./buttons.ts"
import { ColorFieldView } from "./ColorField.tsx"
import { Dropdown } from "./Dropdown.tsx"
import { PreviewText, PreviewToggle, usePreview } from "./FormPreview.tsx"
import {
  afterSending,
  currentValue,
  draftValues,
  formPayload,
  mainLast,
  numberValue,
  offWhy,
  pickedValues,
  rangeBounds,
  startingValues,
  toggled,
  unsendable,
  type Values,
} from "./forms.ts"
import { Button, type Emphasis } from "./kit/Button.tsx"
import { Chip } from "./kit/Chip.tsx"
import { Combobox } from "./kit/Combobox.tsx"
import { Field, Input } from "./kit/Field.tsx"
import { Stepper } from "./kit/Stepper.tsx"
import { Switch } from "./kit/Switch.tsx"
import { tip } from "./kit/tip.ts"
import { ListFieldView } from "./ListField.tsx"
import { MomentFieldView } from "./MomentField.tsx"
import { PairsFieldView } from "./PairsField.tsx"
import { PathField } from "./PathField.tsx"
import { PicksView } from "./PicksView.tsx"
import type { Answering } from "./requests.ts"
import { SegmentedChoice } from "./SegmentedChoice.tsx"
import { SliderFieldView } from "./SliderField.tsx"

export type CardPlacing = { readonly slot: HTMLElement | null; readonly named: string | null }

export const CardForm = createContext<CardPlacing | null>(null)

export type Paged = { readonly onSent: () => void; readonly onCancel: (() => void) | null }

export const PagedForm = createContext<Paged | null>(null)

type Props = {
  draft: string
  form: Form
  pending: string | undefined
  onAct: (action: Action) => Promise<boolean>
  answering?: Answering
}

type ControlProps = {
  id: string
  field: FormField
  value: string
  onChange: (value: string) => void
}

type ChoiceProps = {
  label: string
  options: readonly ChoiceOption[]
  value: string
  emphasis: Emphasis | null
  className: string
  onChange: (value: string) => void
  children: ReactNode
}

function ChoiceDropdown({ label, options, value, emphasis, className, onChange, children }: ChoiceProps) {
  return (
    <Dropdown
      label={label}
      current={value}
      choices={options.map((option) => ({
        value: option.value,
        name: option.label,
        description: null,
        group: null,
      }))}
      emphasis={emphasis}
      className={className}
      onChoose={onChange}
    >
      {children}
    </Dropdown>
  )
}

const PATH_UNITS = { file: "file-path", folder: "folder-path" } as const

const pickedLabel = (options: readonly ChoiceOption[], value: string) =>
  options.find((option) => option.value === value)?.label ?? value

function FormControl({ id, field, value, onChange }: ControlProps) {
  const { input, label } = field
  if (input._tag === "picks")
    return (
      <PicksView
        id={id}
        picks={input}
        chosen={pickedValues(value)}
        onPick={(option) => onChange(toggled(input, value, option))}
        onPickAgain={(option) => onChange(toggled(input, value, option))}
      />
    )
  if (input._tag === "choice" && segmented(input.value.length, field.segmented))
    return (
      <SegmentedChoice
        label={label}
        options={input.value.map((option) => ({ value: option.value, name: option.label }))}
        current={value}
        onChoose={onChange}
      />
    )
  if (input._tag === "choice")
    return (
      <ChoiceDropdown
        label={label}
        options={input.value}
        value={value}
        emphasis="secondary"
        className="choice-pick"
        onChange={onChange}
      >
        {pickedLabel(input.value, value)}
      </ChoiceDropdown>
    )
  if (input._tag === "number")
    return (
      <Stepper
        label={label}
        value={numberValue(input, value)}
        bounds={rangeBounds(input)}
        suffix={input.suffix ?? undefined}
        onChange={(next) => onChange(String(next))}
      />
    )
  if (input._tag === "toggle")
    return <Switch label={label} on={value === "true"} onChange={(on) => onChange(String(on))} />
  if (input._tag === "path")
    return <PathField label={label} value={value} unit={PATH_UNITS[input.value]} onChange={onChange} />
  if (input._tag === "combo")
    return (
      <Combobox
        label={label}
        value={value}
        choices={input.value.map((option) => ({
          value: option.value,
          name: option.label,
          description: null,
          group: null,
        }))}
        size="wide"
        onChange={onChange}
      />
    )
  if (input._tag === "removable")
    return (
      <div className="kit-form-removable">
        <pre id={id} className="kit-form-quote">
          {value}
        </pre>
        <button
          type="button"
          className="tp-close"
          aria-label={`Leave out ${label}`}
          {...tip(`Leave out ${label}`)}
          onClick={() => onChange("")}
        >
          ×
        </button>
      </div>
    )
  if (input._tag === "lines")
    return (
      <textarea
        id={id}
        className="kit-form-text"
        rows={3}
        placeholder={input.value}
        value={value}
        onChange={(event) => onChange(event.target.value)}
      />
    )
  if (input._tag === "list") return <ListFieldView id={id} list={input} value={value} onChange={onChange} />
  if (input._tag === "pairs") return <PairsFieldView label={label} pairs={input} value={value} onChange={onChange} />
  if (input._tag === "moment") return <MomentFieldView label={label} moment={input} value={value} onChange={onChange} />
  if (input._tag === "slider") return <SliderFieldView id={id} slider={input} value={value} onChange={onChange} />
  if (input._tag === "color") return <ColorFieldView label={label} color={input} value={value} onChange={onChange} />
  return (
    <Input
      id={id}
      size="wide"
      placeholder={input.value}
      value={value}
      onChange={(event) => onChange(event.target.value)}
    />
  )
}

type ButtonProps = {
  form: Form
  values: Values
  button: Action
  pending: string | undefined
  main: boolean
  onSend: (action: Action) => void
}

function FormButton({ form, values, button, pending, main, onSend }: ButtonProps) {
  const why = unsendable(form, values) ?? offWhy(form, values, button.request)
  const busy = pending === button.label
  return (
    <Button
      {...lookOf(button, main ? "primary" : "secondary")}
      size="small"
      disabled={pending !== undefined || why !== null}
      title={why ?? undefined}
      aria-busy={busy}
      onClick={() => onSend(button)}
    >
      {busy ? BUSY : button.label}
      {main && !busy && <kbd>⌘↩</kbd>}
    </Button>
  )
}

const sendingMain =
  (form: Form, values: Values, pending: string | undefined, onSend: (action: Action) => void) =>
  (event: KeyboardEvent<HTMLFormElement>) => {
    const usable =
      unsendable(form, values) === null
        ? form.buttons.find((button) => offWhy(form, values, button.request) === null)
        : undefined
    if (event.key !== "Enter" || !event.metaKey || usable === undefined || pending !== undefined) return
    event.preventDefault()
    onSend(usable)
  }

type CardFieldProps = ControlProps & { card: CardPlacing }

const focusOnce = (area: HTMLTextAreaElement | null) => area?.focus({ preventScroll: true })

function CardField({ id, field, value, onChange, card }: CardFieldProps) {
  const { input, label } = field
  if (input._tag === "choice") {
    const picker = (
      <ChoiceDropdown
        label={label}
        options={input.value}
        value={value}
        emphasis={null}
        className="card-choice"
        onChange={onChange}
      >
        {label} <b className="card-choice-pick">{pickedLabel(input.value, value)}</b>
      </ChoiceDropdown>
    )
    return card.slot === null ? picker : createPortal(picker, card.slot)
  }
  if (input._tag === "removable")
    return value === "" ? null : (
      <div className="card-context">
        <Chip
          label={card.named ?? label}
          tone="accent"
          onRemove={() => onChange("")}
          removeLabel={`Leave out ${label}`}
        />
        <pre id={id} className="ask-card-quote">
          {value}
        </pre>
      </div>
    )
  if (input._tag === "lines")
    return (
      <textarea
        id={id}
        ref={focusOnce}
        className="ask-card-field"
        aria-label={label}
        placeholder={input.value}
        rows={3}
        value={value}
        onChange={(event) => onChange(event.target.value)}
      />
    )
  return <FormControl id={id} field={field} value={value} onChange={onChange} />
}

type CardProps = {
  form: Form
  values: Values
  pending: string | undefined
  card: CardPlacing
  onChange: (name: string, value: string) => void
  onSend: (action: Action) => void
}

function CardFormView({ form, values, pending, card, onChange, onSend }: CardProps) {
  const id = useId()
  const shown = mainLast(form.buttons)
  return (
    <form
      className="card-form"
      onSubmit={(event) => event.preventDefault()}
      onKeyDown={sendingMain(form, values, pending, onSend)}
    >
      {form.fields.map((field) => (
        <CardField
          key={field.name}
          id={`${id}-${field.name}`}
          field={field}
          value={currentValue(field, values)}
          card={card}
          onChange={(value) => onChange(field.name, value)}
        />
      ))}
      <div className="ask-card-foot">
        <span className="hint">Esc</span>
        <span className="grow" />
        {shown.map((button) => (
          <FormButton
            key={button.label}
            form={form}
            values={values}
            button={button}
            pending={pending}
            main={button === form.buttons[0]}
            onSend={onSend}
          />
        ))}
      </div>
    </form>
  )
}

export function FormView({ draft, form, pending, onAct, answering }: Props) {
  const [kept, setKept] = useAtom(formDraftAtom(draft))
  const card = useContext(CardForm)
  const paged = useContext(PagedForm)
  const drafted = draftValues(kept, form)
  const outdated = kept !== null && drafted === null
  const values = drafted ?? startingValues(form)
  const id = useId()
  const previewId = `${id}-preview`
  const preview = usePreview(answering, form, values)
  const send = (action: Action) =>
    onAct({ ...action, payload: formPayload(form, action.payload, values) }).then((sent) => {
      if (!sent) return
      setKept({ values: afterSending(form, values), sentFrom: startingValues(form) })
      paged?.onSent()
    })
  const changed = (name: string, value: string) => setKept({ values: { ...values, [name]: value }, sentFrom: null })
  useEffect(() => {
    if (outdated) setKept(null)
  }, [outdated, setKept])
  const cancel = () => {
    setKept(null)
    paged?.onCancel?.()
  }
  if (card !== null)
    return (
      <CardFormView
        form={form}
        values={values}
        pending={pending}
        card={card}
        onChange={changed}
        onSend={(action) => void send(action)}
      />
    )
  return (
    <form
      className="kit-form"
      data-anchor={form.anchor ?? undefined}
      tabIndex={form.anchor === null ? undefined : -1}
      onSubmit={(event) => event.preventDefault()}
      onKeyDown={paged === null ? undefined : sendingMain(form, values, pending, (action) => void send(action))}
    >
      {form.fields.map((field) => {
        const fieldId = `${id}-${field.name}`
        const onChange = (value: string) => changed(field.name, value)
        const value = currentValue(field, values)
        const { _tag } = field.input
        if (_tag === "pairs" || _tag === "moment" || _tag === "color")
          return (
            <Field key={field.name} label={field.label} group>
              <FormControl id={fieldId} field={field} value={value} onChange={onChange} />
            </Field>
          )
        if (field.input._tag === "picks")
          return (
            <Field key={field.name} label={field.label} group className="kit-form-picks">
              <FormControl id={fieldId} field={field} value={value} onChange={onChange} />
            </Field>
          )
        if (field.input._tag === "removable" && value === "") return null
        if (field.input._tag === "choice" || field.input._tag === "toggle")
          return (
            <Field key={field.name} label={field.label} layout="inline">
              <FormControl id={fieldId} field={field} value={value} onChange={onChange} />
            </Field>
          )
        return (
          <Field key={field.name} label={field.label}>
            {(control) => <FormControl id={control.id} field={field} value={value} onChange={onChange} />}
          </Field>
        )
      })}
      <div className="kit-form-buttons">
        {preview && <PreviewToggle preview={preview} controls={previewId} />}
        {paged?.onCancel && (
          <Button size="small" disabled={pending !== undefined} onClick={cancel}>
            Cancel
          </Button>
        )}
        {(paged === null ? form.buttons : mainLast(form.buttons)).map((button) => (
          <FormButton
            key={button.label}
            form={form}
            values={values}
            button={button}
            pending={pending}
            main={paged !== null && button === form.buttons[0]}
            onSend={(action) => void send(action)}
          />
        ))}
      </div>
      {preview && <PreviewText preview={preview} id={previewId} />}
    </form>
  )
}
