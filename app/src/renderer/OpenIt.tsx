import { Button } from "./kit/Button.tsx"

export const OPEN_IT = "Open it"

export function OpenIt({ title, onClick }: { title: string; onClick: () => void }) {
  return (
    <Button emphasis="quiet" size="small" aria-label={`${OPEN_IT}: ${title}`} onClick={onClick}>
      {OPEN_IT}
    </Button>
  )
}
