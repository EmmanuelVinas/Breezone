import { QueryClient } from "@tanstack/react-query"

/** The app's cache, also reached outside React (see `expected-state`). */
export const queryClient = new QueryClient({
  defaultOptions: {
    queries: { retry: 1, refetchOnWindowFocus: true, staleTime: 10_000 },
  },
})
