import type {
  DashboardBlock,
  DashboardLayout,
  DashboardSize,
  DeviceView,
  Room,
  TraitField,
  TraitInfo,
} from "@/lib/api"
import { deviceType, typeOrder } from "@/lib/device-icons"
import { lang, t } from "@/lib/i18n"

/** The kinds of blocks of the overview, as the server knows them. */
export type BlockType =
  | "energy"
  | "surplus"
  | "group"
  | "device"
  | "chart"
  | "weather"
  | "scenes"
  | "price"
  | "price_now"
  | "energy_kpis"
  | "energy_flow"
  | "energy_curve"
  | "energy_lines"
  | "energy_bars"
  | "energy_breakdown"
  | "energy_measures"
  | "energy_surplus"
  | "zone_history"
  | "air_quality"
  | "light_scenes"
  | "light_panel"
  | "charger"
  | "charger_curve"
  | "solar_today"
  | "solar_days"
  | "solar_panels"
  | "solar_forecast"
  | "ventilation_house"
  | "ventilation_rooms"
  | "spacer"
  | "linky"
  | "light_room"
  | "shutter_room"
  | "ventilation_valves"
  | "solar_kpis"
  | "climate_zones"
  | "climate_devices"
  | "climate_heaters"
  | "plug_summary"
  | "plug_room"
  | "plug_buttons"
  | "plug_remotes"
  | "plug_vacuums"
  | "plug_fans"
  | "favorites"

export type EnergyFlow = "solar" | "home" | "battery" | "grid"

export const BLOCK_LABEL: Record<BlockType, string> = {
  energy: t("Mesure d'énergie"),
  surplus: t("Surplus solaire"),
  group: t("Pièce ou type d'appareils (affichage)"),
  device: t("Appareil, avec ses commandes"),
  chart: t("Graphique"),
  weather: t("Météo"),
  price: t("Prix de l'électricité"),
  price_now: t("Prix et couleur Tempo (petit)"),
  scenes: t("Scènes"),
  energy_kpis: t("Chiffres de la période"),
  energy_flow: t("Flux en direct"),
  energy_curve: t("Courbe de la journée"),
  energy_lines: t("Consommation par ligne"),
  energy_bars: t("Énergie jour par jour"),
  energy_breakdown: t("Répartition par usage"),
  energy_measures: t("Appareils mesurés"),
  energy_surplus: t("Pilotage sur le surplus"),
  zone_history: t("Historique d'une zone"),
  air_quality: t("Qualité de l'air d'une zone"),
  light_scenes: t("Scènes des lumières"),
  light_panel: t("Lumière ou pièce, intensité et couleurs"),
  charger: t("Borne, avec ses commandes"),
  charger_curve: t("Puissance de la borne"),
  solar_today: t("Production de la journée"),
  solar_days: t("Production jour par jour"),
  solar_panels: t("Micro-onduleurs et panneaux"),
  solar_forecast: t("Prévision solaire"),
  ventilation_house: t("Ventilation de la maison"),
  ventilation_rooms: t("Graphique des pièces ventilées"),
  spacer: t("Espace vide"),
  linky: t("Consommation Linky"),
  light_room: t("Lumières d'une pièce"),
  shutter_room: t("Ouvertures d'une pièce"),
  ventilation_valves: t("Bouches de ventilation"),
  solar_kpis: t("Chiffres du solaire"),
  climate_zones: t("Zones de climatisation"),
  climate_devices: t("Chauffages d'un module"),
  climate_heaters: t("Radiateurs"),
  plug_summary: t("Prises : chiffres du jour"),
  plug_room: t("Prises d'une pièce"),
  plug_buttons: t("Boutons sans fil"),
  plug_remotes: t("Télécommandes à codes"),
  plug_vacuums: t("Aspirateurs robots"),
  plug_fans: t("Ventilateurs"),
  favorites: t("Favoris"),
}

/** Where a type of block comes from: the page it is a part of (the menu of blocks groups them). */
export const BLOCK_GROUP: Record<BlockType, string> = {
  energy: t("Vue d'ensemble"),
  surplus: t("Vue d'ensemble"),
  group: t("Vue d'ensemble"),
  device: t("Vue d'ensemble"),
  chart: t("Vue d'ensemble"),
  weather: t("Vue d'ensemble"),
  scenes: t("Vue d'ensemble"),
  price: t("Énergie"),
  price_now: t("Énergie"),
  energy_kpis: t("Énergie"),
  energy_flow: t("Énergie"),
  energy_curve: t("Énergie"),
  energy_lines: t("Énergie"),
  energy_bars: t("Énergie"),
  energy_breakdown: t("Énergie"),
  energy_measures: t("Énergie"),
  energy_surplus: t("Énergie"),
  zone_history: t("Confort thermique"),
  air_quality: t("Confort thermique"),
  light_scenes: t("Lumières"),
  light_panel: t("Lumières"),
  charger: t("Recharge"),
  charger_curve: t("Recharge"),
  solar_today: t("Solaire"),
  solar_days: t("Solaire"),
  solar_panels: t("Solaire"),
  solar_forecast: t("Solaire"),
  ventilation_house: t("Ventilation"),
  ventilation_rooms: t("Ventilation"),
  spacer: t("Vue d'ensemble"),
  linky: t("Énergie"),
  light_room: t("Lumières"),
  shutter_room: t("Ouvertures"),
  ventilation_valves: t("Ventilation"),
  solar_kpis: t("Solaire"),
  climate_zones: t("Confort thermique"),
  climate_devices: t("Confort thermique"),
  climate_heaters: t("Confort thermique"),
  plug_summary: t("Prises et télécommandes"),
  plug_room: t("Prises et télécommandes"),
  plug_buttons: t("Prises et télécommandes"),
  plug_remotes: t("Prises et télécommandes"),
  plug_vacuums: t("Prises et télécommandes"),
  plug_fans: t("Prises et télécommandes"),
  favorites: t("Vue d'ensemble"),
}

export const FLOW_LABEL: Record<EnergyFlow, string> = {
  solar: t("Solaire"),
  home: t("Maison"),
  battery: t("Batterie"),
  grid: t("Réseau"),
}

export const SIZE_LABEL: Record<DashboardSize, string> = {
  quarter: "¼",
  half: "½",
  full: t("Pleine largeur"),
}

/** The size a new block of this type starts with. */
export const DEFAULT_SIZE: Record<BlockType, DashboardSize> = {
  energy: "quarter",
  surplus: "full",
  group: "half",
  device: "quarter",
  chart: "half",
  weather: "full",
  price: "half",
  price_now: "quarter",
  scenes: "full",
  energy_kpis: "full",
  energy_flow: "full",
  energy_curve: "full",
  energy_lines: "full",
  energy_bars: "half",
  energy_breakdown: "half",
  energy_measures: "full",
  energy_surplus: "full",
  zone_history: "half",
  air_quality: "half",
  light_scenes: "full",
  light_panel: "quarter",
  charger: "full",
  charger_curve: "half",
  solar_today: "half",
  solar_days: "half",
  solar_panels: "full",
  solar_forecast: "half",
  ventilation_house: "full",
  ventilation_rooms: "full",
  spacer: "quarter",
  linky: "half",
  light_room: "full",
  shutter_room: "full",
  ventilation_valves: "full",
  solar_kpis: "full",
  climate_zones: "full",
  climate_devices: "full",
  climate_heaters: "full",
  plug_summary: "full",
  plug_room: "full",
  plug_buttons: "full",
  plug_remotes: "full",
  plug_vacuums: "full",
  plug_fans: "full",
  favorites: "full",
}

export const newId = () => Math.random().toString(36).slice(2, 10)

export const block = (
  type: BlockType,
  config: Record<string, unknown> = {},
  size: DashboardSize = DEFAULT_SIZE[type]
): DashboardBlock => ({ id: newId(), type, size, config })

/** What a group block gathers: the devices of a room (`null`: without a room), or of a type. */
export type GroupConfig = {
  room_id?: number | null
  type?: string
  /** Devices left out of the card. */
  hidden?: number[]
  /** The curve a device's line shows (device id → field), over the last 24 hours. */
  charts?: Record<string, string>
}

export function groupDevices(config: GroupConfig, devices: DeviceView[]) {
  const hidden = new Set(config.hidden ?? [])
  return devices
    .filter((d) =>
      config.type !== undefined
        ? deviceType(d).id === config.type
        : d.room_id === (config.room_id ?? null)
    )
    .filter((d) => !hidden.has(d.id))
}

/** Devices worth a line on a card: what a remote or a panel of a solar inverter is not. */
export function shown(d: DeviceView) {
  return (
    !["remote", "other"].includes(deviceType(d).id) &&
    !d.traits.includes("solar.panel@1")
  )
}

/**
 * The overview composed from what the home has, when nobody arranged one: the energy figures of
 * the measures it has, the solar surplus when it is steered, then a card per room (or per type of
 * device), the weather and the scenes.
 */
export function generate(
  by: "room" | "type",
  home: {
    devices: DeviceView[]
    rooms: Room[]
    roles: Partial<
      Record<"grid" | "solar" | "battery" | "consumption", boolean>
    >
    surplus: boolean
    scenes: boolean
    /** This server has a tariff of electricity. */
    priced?: boolean
  }
): DashboardLayout {
  const blocks: DashboardBlock[] = []
  const { roles } = home
  if (home.devices.some((d) => d.favorite)) blocks.push(block("favorites"))
  if (roles.solar) blocks.push(block("energy", { flow: "solar" }))
  if (roles.grid || roles.consumption)
    blocks.push(block("energy", { flow: "home" }))
  if (roles.battery) blocks.push(block("energy", { flow: "battery" }))
  if (roles.grid) blocks.push(block("energy", { flow: "grid" }))
  if (home.surplus) blocks.push(block("surplus"))
  if (home.priced) blocks.push(block("price"))
  const devices = home.devices.filter(shown)
  if (by === "room") {
    for (const r of home.rooms)
      if (devices.some((d) => d.room_id === r.id))
        blocks.push(block("group", { room_id: r.id }))
    if (devices.some((d) => d.room_id === null))
      blocks.push(block("group", { room_id: null }))
  } else {
    const types = [
      ...new Map(
        devices.map((d) => [deviceType(d).id, deviceType(d)])
      ).values(),
    ]
    types.sort((a, b) => typeOrder(a) - typeOrder(b))
    for (const type of types) blocks.push(block("group", { type: type.id }))
  }
  blocks.push(block("weather"))
  if (home.scenes) blocks.push(block("scenes"))
  return { version: 1, blocks }
}

/** The fields of a device worth a chart: its measures kept in history, with their label. */
export function chartFields(d: DeviceView, traits: TraitInfo[]) {
  const out: { name: string; label: string; unit?: string }[] = []
  for (const id of d.traits) {
    const trait = traits.find((x) => `${x.trait}@${x.version}` === id)
    for (const f of trait?.state ?? [])
      if (
        numeric(f) &&
        f.history !== false &&
        !out.some((o) => o.name === f.name)
      )
        out.push({ name: f.name, label: f.label[lang()], unit: f.unit })
  }
  return out
}

const numeric = (f: TraitField) => f.type === "number" || f.type === "integer"

/** The energy flows the home has a measure of (none while that is not known). */
export function measuredFlows(
  roles:
    | Partial<Record<"grid" | "solar" | "battery" | "consumption", boolean>>
    | undefined
): EnergyFlow[] {
  if (!roles) return []
  return (
    [
      roles.solar && "solar",
      (roles.grid || roles.consumption) && "home",
      roles.battery && "battery",
      roles.grid && "grid",
    ] as (EnergyFlow | false | undefined)[]
  ).filter((f): f is EnergyFlow => !!f)
}

/** Whether a block has something to show here: an energy measure the home has, a steered surplus. */
export function worthShowing(
  b: DashboardBlock,
  home: { flows: EnergyFlow[]; surplus: boolean; live: boolean }
) {
  if (b.type === "surplus") return home.surplus
  // Linky alone gives no live figure: nothing to show there.
  if (b.type === "energy_flow") return home.live
  if (b.type !== "energy") return true
  const flows = Array.isArray(b.config.flows)
    ? (b.config.flows as EnergyFlow[])
    : [(b.config.flow as EnergyFlow | undefined) ?? "solar"]
  return flows.some((f) => home.flows.includes(f))
}

/** The outdoor temperature, from the weather of the installation: a curve any chart may add. */
export const OUTDOOR = "weather.outdoor"

/** What a chart block shows: curves of measures, or the comfort of a zone day by day. */
export type ChartView = "curves" | "comfort"

/** The curves of a chart block (a single `field` before several could be chosen). */
export function chartSeries(c: Record<string, unknown>): string[] {
  if (Array.isArray(c.fields)) return c.fields as string[]
  return typeof c.field === "string" ? [c.field] : []
}

/** The Airzone zone a device is, which keeps a day-by-day comfort. */
export function zoneOf(d: DeviceView) {
  const r = d.reference as { system_id?: unknown; zone_id?: unknown } | null
  if (d.source !== "airzone" || d.installation_id === null || !r) return
  if (typeof r.system_id !== "number" || typeof r.zone_id !== "number") return
  return {
    installation_id: d.installation_id,
    system_id: r.system_id,
    zone_id: r.zone_id,
  }
}

/** The energy page as it comes, before anyone arranges it. */
export function energyLayout(
  priced: boolean,
  consumers: boolean
): DashboardBlock[] {
  return [
    block("energy_kpis"),
    ...(priced ? [block("price", {}, "full")] : []),
    block("energy_flow"),
    block("energy_curve"),
    ...(consumers ? [block("energy_lines")] : []),
    block("energy_bars"),
    block("energy_breakdown"),
    block("energy_measures"),
    block("energy_surplus"),
  ]
}

/** A block of a layout composed by the page: its id stays the same from one render to the next. */
const fixed = (
  id: string,
  type: BlockType,
  config: Record<string, unknown> = {},
  size?: DashboardSize
): DashboardBlock => ({ ...block(type, config, size), id })

/** The rooms that have devices of a kind, in their order, then « without a room » when some have none. */
function roomsOf(rooms: Room[], devices: DeviceView[]): (number | null)[] {
  return [
    ...rooms
      .filter((r) => devices.some((d) => d.room_id === r.id))
      .map((r) => r.id),
    ...(devices.some((d) => d.room_id === null) ? [null] : []),
  ]
}

/** The lights page as it comes: the scenes over several rooms, then a block per room. */
export function lightsLayout(
  rooms: Room[],
  lights: DeviceView[]
): DashboardBlock[] {
  return [
    fixed("scenes", "light_scenes", { wide: true }),
    ...roomsOf(rooms, lights).map((r) =>
      fixed(`room-${r}`, "light_room", { room_id: r })
    ),
  ]
}

/** The shutters page as it comes: a block per room. */
export function shuttersLayout(
  rooms: Room[],
  covers: DeviceView[]
): DashboardBlock[] {
  return roomsOf(rooms, covers).map((r) =>
    fixed(`room-${r}`, "shutter_room", { room_id: r })
  )
}

/** The plugs page as it comes: the day's figures, a block per room, the buttons, the remotes. */
export function plugsLayout(
  rooms: Room[],
  plugs: DeviceView[]
): DashboardBlock[] {
  return [
    fixed("summary", "plug_summary"),
    ...roomsOf(rooms, plugs).map((r) =>
      fixed(`room-${r}`, "plug_room", { room_id: r })
    ),
    fixed("buttons", "plug_buttons"),
    fixed("remotes", "plug_remotes"),
    fixed("vacuums", "plug_vacuums"),
    fixed("fans", "plug_fans"),
  ]
}

/** The ventilation page as it comes: the house, then its valves. */
export function ventilationLayout(): DashboardBlock[] {
  return [
    fixed("house", "ventilation_house"),
    fixed("valves", "ventilation_valves"),
  ]
}

/** The charging page as it comes: each charger with its controls. */
export function chargingLayout(chargers: DeviceView[]): DashboardBlock[] {
  return chargers.map((d) =>
    fixed(`charger-${d.id}`, "charger", { device_id: d.id })
  )
}

/** The solar page as it comes: its figures, the panels, the curve and the days, the forecast. */
export function solarLayout(
  inverters: boolean,
  forecast: boolean
): DashboardBlock[] {
  if (!inverters)
    return forecast
      ? [
          fixed("forecast", "solar_forecast", {}, "full"),
          fixed("today", "solar_today", {}, "full"),
          fixed("surplus", "energy_surplus"),
        ]
      : []
  return [
    fixed("kpis", "solar_kpis"),
    fixed("panels", "solar_panels"),
    fixed("today", "solar_today", {}, "half"),
    fixed("days", "solar_days", {}, "half"),
    ...(forecast ? [fixed("forecast", "solar_forecast", {}, "full")] : []),
    fixed("surplus", "energy_surplus"),
  ]
}

/**
 * The Confort thermique page as it comes: a block per group of zones of the installation, the
 * electric heaters by room, then a block per module that heats or cools (the pellet stoves).
 */
export function climateLayout(
  groups: (string | null)[],
  sources: string[] = [],
  heaters = false
): DashboardBlock[] {
  return [
    ...groups.map((g) =>
      fixed(`group-${g ?? ""}`, "climate_zones", { group: g })
    ),
    ...(heaters ? [fixed("heaters", "climate_heaters", {})] : []),
    ...sources.map((s) =>
      fixed(`devices-${s}`, "climate_devices", { source: s })
    ),
  ]
}

/** The heating or cooling devices of the modules (not the zones of Airzone). */
export const isModuleClimate = (d: DeviceView) =>
  d.kind === "climate.zone" && d.source !== "airzone"

/** What Confort thermique shows besides the zones of Airzone: those devices and the electric heaters. */
export const isThermal = (d: DeviceView) =>
  isModuleClimate(d) || d.kind === "climate.heater"
