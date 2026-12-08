import { useState } from "react"
import { useMutation, useQueryClient } from "@tanstack/react-query"
import { Loader2, Plus } from "lucide-react"
import { toast } from "sonner"
import { api } from "@/lib/api"
import { t } from "@/lib/i18n"
import { Button } from "@/components/ui/button"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectSeparator,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import { errorText } from "@/lib/format"
import { useAllRooms, useChosenRooms } from "@/lib/selected-installation"

const NEW = "new"

/**
 * The room of a device, with a new room created on the spot. Only the rooms of the installation
 * chosen are offered (see [useChosenRooms]), with the one the device is in.
 */
export function RoomSelect({
  deviceId,
  roomId,
  className,
}: {
  deviceId: number
  roomId: number | null
  className?: string
}) {
  const qc = useQueryClient()
  const chosen = useChosenRooms() ?? []
  const every = useAllRooms().data ?? []
  const current = every.find((r) => r.id === roomId)
  const rooms =
    current && !chosen.some((r) => r.id === current.id)
      ? [current, ...chosen]
      : chosen
  const [naming, setNaming] = useState(false)
  const [name, setName] = useState("")
  const place = useMutation({
    mutationFn: (room_id: number | null) =>
      api.updateDevice(deviceId, { room_id }),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["devices"] }),
    onError: (e) => toast.error(errorText(e)),
  })
  const create = useMutation({
    mutationFn: (name: string) =>
      api.createRoom({ name, position: every.length }),
    onSuccess: (room) => {
      qc.invalidateQueries({ queryKey: ["rooms"] })
      place.mutate(room.id)
      setNaming(false)
      setName("")
    },
    onError: (e) => toast.error(errorText(e)),
  })
  // While saving: the room chosen shows at once, with a spinner, until the devices are read again.
  const shown = place.isPending ? place.variables : roomId
  return (
    <>
      <Select
        value={shown ? String(shown) : "none"}
        onValueChange={(v) =>
          v === NEW
            ? setNaming(true)
            : place.mutate(v === "none" ? null : Number(v))
        }
      >
        <SelectTrigger
          className={className}
          aria-label={t("Pièce")}
          aria-busy={place.isPending || undefined}
        >
          {place.isPending && (
            <Loader2 className="animate-spin text-muted-foreground" />
          )}
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          <SelectItem value="none">{t("Sans pièce")}</SelectItem>
          {rooms.map((r) => (
            <SelectItem key={r.id} value={String(r.id)}>
              {r.name}
            </SelectItem>
          ))}
          <SelectSeparator />
          <SelectItem value={NEW}>
            <Plus /> {t("Nouvelle pièce…")}
          </SelectItem>
        </SelectContent>
      </Select>
      <Dialog open={naming} onOpenChange={setNaming}>
        <DialogContent>
          <form
            className="grid gap-4"
            onSubmit={(e) => {
              e.preventDefault()
              if (name.trim()) create.mutate(name.trim())
            }}
          >
            <DialogHeader>
              <DialogTitle>{t("Nouvelle pièce")}</DialogTitle>
              <DialogDescription>
                {t("L'appareil y est rangé dès sa création.")}
              </DialogDescription>
            </DialogHeader>
            <Input
              autoFocus
              value={name}
              maxLength={60}
              placeholder={t("Salon, Chambre parents…")}
              aria-label={t("Nom de la pièce")}
              onChange={(e) => setName(e.target.value)}
            />
            <DialogFooter>
              <Button
                type="button"
                variant="ghost"
                onClick={() => setNaming(false)}
              >
                {t("Annuler")}
              </Button>
              <Button type="submit" disabled={!name.trim() || create.isPending}>
                {t("Créer")}
              </Button>
            </DialogFooter>
          </form>
        </DialogContent>
      </Dialog>
    </>
  )
}
