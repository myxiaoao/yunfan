// The live table of connections.
import { Text, View } from "nsh";
import { DataTable, type DataTableColumn } from "nsh/base";
import { bytes, rate } from "./format";
import { snapshot } from "./kernel";

const COLUMNS: DataTableColumn[] = [
  { key: "host", title: "目标", width: 220, grow: 1 },
  { key: "process", title: "进程", width: 130, grow: 1 },
  { key: "node", title: "节点", width: 160, grow: 1 },
  { key: "rule", title: "规则", width: 140, grow: 1 },
  { key: "download", title: "下载", width: 120, align: "end" },
  { key: "upload", title: "上传", width: 120, align: "end" },
];

export function Connections() {
  return (
    <View class="flex-1">
      <Text class="px-4 pb-2 text-sm text-muted-foreground">
        {`${snapshot().connections.length} 个连接 · 下载 ${bytes(snapshot().download)} · 上传 ${bytes(snapshot().upload)}`}
      </Text>
      <DataTable
        class="flex-1"
        columns={COLUMNS}
        data={snapshot().connections.map((c) => ({ ...c, download: rate(c.download), upload: rate(c.upload) }))}
        classes={{
          headerCell: "px-4 text-xs text-muted-foreground",
          cell: "px-4 text-sm text-foreground",
          rowHover: "bg-muted",
        }}
      />
    </View>
  );
}
