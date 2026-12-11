import type { ReactNode } from "react"
import { TriangleAlert, type LucideIcon } from "lucide-react"
import { cn } from "@/lib/utils"

/**
 * Something the user should know at the top of the pages: a linked server that no longer answers,
 * and any other message to come.
 */
export type Notice = {
  /** Stable, for React. */
  key: string
  title: ReactNode
  text?: ReactNode
  tone?: "warning" | "error"
  icon?: LucideIcon
  /** A button or a link, on the right. */
  action?: ReactNode
}

const TONES = {
  warning: {
    box: "border-amber-400/45 bg-amber-400/5",
    icon: "text-amber-400",
  },
  error: {
    box: "border-destructive/50 bg-destructive/5",
    icon: "text-destructive",
  },
}

export function NoticeLine({ notice }: { notice: Notice }) {
  const tone = TONES[notice.tone ?? "warning"]
  const Icon = notice.icon ?? TriangleAlert
  return (
    <div
      role="alert"
      className={cn(
        "flex flex-wrap items-center gap-3 rounded-3xl border px-4 py-3 text-sm",
        tone.box
      )}
    >
      <Icon className={cn("size-5 shrink-0", tone.icon)} />
      <div className="min-w-0 flex-1">
        <span className="font-medium">{notice.title}</span>
        {notice.text && (
          <span className="text-muted-foreground"> · {notice.text}</span>
        )}
      </div>
      {notice.action}
    </div>
  )
}

export function NoticeList({ notices }: { notices: Notice[] }) {
  if (!notices.length) return null
  return (
    <div className="mb-6 grid gap-3">
      {notices.map((n) => (
        <NoticeLine key={n.key} notice={n} />
      ))}
    </div>
  )
}
