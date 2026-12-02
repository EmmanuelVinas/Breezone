import { useEffect, useMemo, useState } from "react"
import { keepPreviousData, useQuery } from "@tanstack/react-query"
import type { DeviceView } from "@/lib/api"
import { devicePicture } from "@/lib/api"
import { cn } from "@/lib/utils"

/** How long a new picture takes to show over the one before (ms). */
const FADE_MS = 600

/** The last picture of a camera, fetched again when a newer one is told; the one before stays
 * while the next is read, so that the card never goes blank. */
export function useCameraPicture(device: DeviceView | undefined) {
  const imageAt =
    typeof device?.state?.image_at === "number" ? device.state.image_at : null
  const picture = useQuery({
    queryKey: ["picture", device?.id, imageAt],
    queryFn: () => devicePicture(device!.id),
    enabled: !!device && imageAt !== null,
    staleTime: Infinity,
    retry: false,
    placeholderData: keepPreviousData,
  })
  const url = useMemo(
    () => (picture.data ? URL.createObjectURL(picture.data) : null),
    [picture.data]
  )
  // Let go once the next one has faded in over it.
  useEffect(
    () => () => {
      if (url) setTimeout(() => URL.revokeObjectURL(url), FADE_MS * 3)
    },
    [url]
  )
  return { url, picture, imageAt }
}

/** A picture that fades from the one before to the next, once the next is loaded. */
export function FadingPicture({
  src,
  alt,
  className,
}: {
  src: string
  alt: string
  className?: string
}) {
  // Oldest first: the last one is drawn on top, the others below until it has come in.
  const [layers, setLayers] = useState([{ src, shown: true }])
  if (layers[layers.length - 1].src !== src)
    setLayers([...layers.slice(-1), { src, shown: false }])
  return (
    <div className={cn("relative overflow-hidden", className)}>
      {layers.map((l, i) => (
        <img
          key={l.src}
          src={l.src}
          alt={i === layers.length - 1 ? alt : ""}
          className={cn(
            "absolute inset-0 size-full object-cover transition-opacity ease-out",
            l.shown ? "opacity-100" : "opacity-0"
          )}
          style={{ transitionDuration: `${FADE_MS}ms` }}
          onLoad={() =>
            setLayers((all) =>
              all.map((x) => (x.src === l.src ? { ...x, shown: true } : x))
            )
          }
          onTransitionEnd={() =>
            setLayers((all) =>
              all[all.length - 1].src === l.src ? all.slice(-1) : all
            )
          }
        />
      ))}
    </div>
  )
}
