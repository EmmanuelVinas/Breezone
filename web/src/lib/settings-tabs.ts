import type { Installation } from "@/lib/api"
import { goesWith } from "@/lib/selected-installation"
import { t } from "@/lib/i18n"

export type SettingsTab = { id: string; label: string }

/**
 * Whether this server's own settings (its modules, rooms, users, the devices signed in to it…)
 * belong to the installation chosen:
 * not when it is another server's, shared here, while this server has its own.
 */
export function serverSettingsApply(
  chosen: Installation | null | undefined,
  all: Installation[]
): boolean {
  return goesWith({ installation_id: null }, chosen, all)
}

/**
 * The tabs of the settings: those of this server only when they apply to the installation chosen
 * ([serverSettingsApply]), its administration to its administrators only; the user's account
 * always.
 */
export function settingsTabs(
  admin: boolean,
  serverApplies: boolean
): SettingsTab[] {
  const manage = admin && serverApplies
  return [
    ...(manage
      ? [
          { id: "breezone", label: "Breezone" },
          { id: "servers", label: t("Serveurs") },
          { id: "users", label: t("Utilisateurs") },
          { id: "modules", label: t("Modules") },
          { id: "accounts", label: t("Comptes et services") },
          { id: "rooms", label: t("Pièces") },
          { id: "electricity", label: t("Électricité") },
        ]
      : []),
    ...(serverApplies
      ? [{ id: "devices", label: t("Appareils connectés") }]
      : []),
    { id: "account", label: t("Mon compte") },
  ]
}
