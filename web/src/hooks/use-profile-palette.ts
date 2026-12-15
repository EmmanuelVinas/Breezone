import { useEffect } from "react"
import { useQuery } from "@tanstack/react-query"
import { api } from "@/lib/api"
import { applyPalette } from "@/lib/palette"

/** Applies the theme of the web UI chosen in the profile. */
export function useProfilePalette() {
  const me = useQuery({ queryKey: ["me"], queryFn: api.me, staleTime: 60_000 })
  const theme = me.data?.web_theme
  useEffect(() => {
    if (theme !== undefined) applyPalette(theme)
  }, [theme])
}
