import { useEffect, useState } from "react"
import type { Connection } from "./connection.ts"
import { ImageDialog } from "./ImageBlock.tsx"
import { contentUrl } from "./images.ts"
import { Chip } from "./kit/Chip.tsx"

type Props = { connection: Connection; label: string; image: string; onRemove: () => void }

const TYPE = "image/png"

const useThumbnail = (connection: Connection, image: string, label: string) => {
  const [url, setUrl] = useState<string>()
  useEffect(() => {
    let current = true
    contentUrl(connection, image, TYPE, label).then(
      (made) => current && setUrl(made),
      () => current && setUrl(undefined),
    )
    return () => {
      current = false
    }
  }, [connection, image, label])
  return url
}

export function PictureChip({ connection, label, image, onRemove }: Props) {
  const url = useThumbnail(connection, image, label)
  const [open, setOpen] = useState(false)
  return (
    <>
      <Chip
        label={label}
        tone="accent"
        leading={url !== undefined && <img className="kit-chip-thumb" src={url} alt="" />}
        openLabel={`${label}. Show full size`}
        disabled={url === undefined}
        onClick={() => setOpen(true)}
        onRemove={onRemove}
        removeLabel={`Remove ${label}`}
        className="picture-chip"
      />
      {open && url !== undefined && <ImageDialog url={url} alt={label} title={label} onClose={() => setOpen(false)} />}
    </>
  )
}
