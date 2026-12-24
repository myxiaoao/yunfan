// Rows to compare, with columns to sort by.
import { split } from "nsh";
import { DataTable, type DataTableProps } from "nsh/base";
import { Empty } from "./layout";

export type { DataTableColumn, DataTableContextMenu, DataTableSort } from "nsh/base";

export function Table(
  props: Omit<DataTableProps, "class" | "classes" | "empty"> & { accessibilityLabel: string; empty: string },
) {
  const [own, rest] = split(props, ["empty"]);
  return (
    <DataTable
      class="flex-1"
      classes={{
        headerCell: "px-4 text-xs text-muted-foreground",
        cell: "px-4 text-sm text-foreground tabular-nums",
        rowHover: "bg-muted",
        sortAscending: "text-muted-foreground opacity-40 selected:text-foreground selected:opacity-100",
        sortDescending: "text-muted-foreground opacity-40 selected:text-foreground selected:opacity-100",
      }}
      empty={<Empty text={own.empty} />}
      {...rest}
    />
  );
}
