import { Button } from "./kit/Button.tsx"
import { tip } from "./kit/tip.ts"

type Props = { path: string; folder: string; onAdd: () => void; onDismiss: () => void }

const fileName = (path: string) => path.split("/").filter(Boolean).at(-1) ?? path

const focusOnce = (button: HTMLButtonElement | null) => button?.focus({ preventScroll: true })

export function RevealOffer({ path, folder, onAdd, onDismiss }: Props) {
  return (
    <section className="explorer-offer" aria-label="Reveal in Files">
      <p {...tip(path)}>
        <b>{fileName(path)}</b> isn't in this workspace's Files.
      </p>
      <div className="explorer-offer-buttons">
        <Button
          ref={focusOnce}
          emphasis="primary"
          size="small"
          className="explorer-offer-button"
          title={folder}
          onClick={onAdd}
        >
          Add {fileName(folder)} to Files
        </Button>
        <Button size="small" className="explorer-offer-button" onClick={onDismiss}>
          Not now
        </Button>
      </div>
    </section>
  )
}
