/** The name of the product behind each driver, as shown beside a device. */
export const BRAND: Record<string, string> = {
  airzone: "Airzone",
  shelly: "Shelly",
  hoymiles: "Hoymiles",
  anker: "Anker SOLIX",
  anker_cloud: "Anker SOLIX",
  deye: "Deye",
  tydom: "Delta Dore Tydom",
  trydan: "V2C Trydan",
  hue: "Philips Hue",
  overkiz: "Rexel Energeasy Connect",
  sonos: "Sonos",
  ambiance: "Table d'ambiance",
  homekit: "HomeKit",
  renson: "Renson",
  netatmo: "Legrand Écocompteur",
  ezviz: "EZVIZ",
  esphome: "ESPHome",
  tasmota: "Tasmota",
  tplink: "TP-Link",
  reolink: "Reolink",
  generic_camera: "Caméra générique",
  forecast_solar: "Forecast.Solar",
  hoben: "Hoben",
}

export const brand = (driver: string) => BRAND[driver] ?? driver
