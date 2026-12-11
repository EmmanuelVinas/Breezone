import { NoticeList } from "@/components/notice"
import { useNodeNotices } from "@/components/node-alerts"

/** The notices at the top of every page: add a source here to show a new kind of message. */
export function PageNotices() {
  const nodes = useNodeNotices()
  return (
    <>
      <NoticeList notices={nodes.notices} />
      {nodes.dialog}
    </>
  )
}
