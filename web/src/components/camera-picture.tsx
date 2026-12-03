import { useEffect, useMemo, useState } from "react"
import { keepPreviousData, useQuery } from "@tanstack/react-query"
import type { DeviceView } from "@/lib/api"
import { devicePicture } from "@/lib/api"
import { cn } from "@/lib/utils"

/** How long a new picture takes to show over the one before (ms). */
const FADE_MS = 600

/** The last picture read of each camera, so that coming back to a screen shows it at once. */
const kept = new Map<number, Blob>()
const STORE = "camera-pictures"
const keyOf = (id: number) => `/camera-picture/${id}`

/** The picture kept from an earlier visit: in memory, else in the browser's cache (not there
 * over plain http, where the browser has no cache storage). */
async function keptPicture(id: number): Promise<Blob | null> {
  const mine = kept.get(id)
  if (mine) return mine
  try {
    const store = await globalThis.caches?.open(STORE)
    const hit = await store?.match(keyOf(id))
    const blob = hit ? await hit.blob() : null
    if (blob) kept.set(id, blob)
    return blob
  } catch {
    return null
  }
}

function keep(id: number, blob: Blob) {
  kept.set(id, blob)
  globalThis.caches
    ?.open(STORE)
    .then((c) => c.put(keyOf(id), new Response(blob)))
    .catch(() => {})
}

/** Forgets the kept pictures, on logging out: they may be of someone else's home. */
export function forgetCameraPictures() {
  kept.clear()
  globalThis.caches?.delete(STORE).catch(() => {})
}

/** The last picture of a camera, fetched again when a newer one is told; the one before (or the
 * one kept from an earlier visit) stays while the next is read, so that the card never goes blank. */
export function useCameraPicture(device: DeviceView | undefined) {
  const id = device?.id
  const imageAt =
    typeof device?.state?.image_at === "number" ? device.state.image_at : null
  const earlier = useQuery({
    queryKey: ["picture-kept", id],
    queryFn: () => keptPicture(id!),
    enabled: id !== undefined,
    staleTime: Infinity,
    // Read again on each visit: the map holds the newest picture, the query cache an older one.
    gcTime: 0,
    initialData: id !== undefined ? kept.get(id) : undefined,
  })
  const picture = useQuery({
    queryKey: ["picture", id, imageAt],
    queryFn: async () => {
      const blob = await devicePicture(id!)
      keep(id!, blob)
      return blob
    },
    enabled: id !== undefined && imageAt !== null,
    staleTime: Infinity,
    retry: false,
    placeholderData: keepPreviousData,
  })
  const blob = picture.data ?? earlier.data ?? null
  const url = useMemo(() => (blob ? URL.createObjectURL(blob) : null), [blob])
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
