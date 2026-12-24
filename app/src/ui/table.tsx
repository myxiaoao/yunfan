// Rows to compare, with columns to sort by.
import { DataTable, type DataTableProps } from "nsh/base";

export type { DataTableColumn, DataTableContextMenu, DataTableSort } from "nsh/base";

export function Table(props: Omit<DataTableProps, "class" | "classes"> & { accessibilityLabel: string }) {
  return (
    <DataTable
      class="flex-1"
      classes={{
        headerCell: "px-4 text-xs text-muted-foreground",
        cell: "px-4 text-sm text-foreground",
        rowHover: "bg-muted",
        sortAscending: "text-muted-foreground opacity-40 selected:text-foreground selected:opacity-100",
        sortDescending: "text-muted-foreground opacity-40 selected:text-foreground selected:opacity-100",
      }}
      {...props}
    />
  );
}
