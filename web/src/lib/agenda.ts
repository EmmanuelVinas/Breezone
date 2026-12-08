import type { AgendaItem } from "@/lib/api"

/**
 * The items of the installation chosen, as the other sections of the page show them: an Airzone
 * schedule of that installation, or something touching its zones or the devices that go with it
 * ([shown]); what touches nothing goes everywhere. Before any installation is chosen, all.
 */
export function agendaOf(
  items: AgendaItem[],
  chosen: number | null | undefined,
  shown: Set<number>
): AgendaItem[] {
  if (chosen == null) return items
  return items.filter((i) => {
    if (i.installations.includes(chosen)) return true
    if (i.devices.some((id) => shown.has(id))) return true
    return (
      i.source !== "airzone" &&
      i.devices.length === 0 &&
      i.installations.length === 0
    )
  })
}
