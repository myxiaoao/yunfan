// Rows to compare, with columns to sort by.
import { split } from "nsh";
import { Button, DataTable, type DataTableColumn, type DataTableProps, type DataTableSort } from "nsh/base";
import { t } from "../i18n";
import { FOCUS_RING } from "./button";
import { Icon } from "./icon";
import { Label } from "./label";
import { Empty } from "./layout";
import { TINT } from "./motion";

export type { DataTableColumn, DataTableContextMenu, DataTableSort } from "nsh/base";

export function Table(
  props: Omit<DataTableProps, "class" | "classes" | "empty" | "columns" | "sort" | "onSortChange"> & {
    accessibilityLabel: string;
    empty: string;
    /** For a search that found nothing. */
    onClear?: () => void;
    columns: DataTableColumn[];
    sort: DataTableSort | null;
    onSortChange: (sort: DataTableSort | null) => void;
  },
) {
  const [own, rest] = split(props, ["empty", "onClear", "columns", "sort", "onSortChange"]);
  // The table's own sort button has no name for screen readers, and is a small target.
  const columns = () => own.columns.map((column) => ({ ...column, sortable: false }));
  return (
    <DataTable
      class="flex-1 border-t border-border bg-background"
      classes={{
        headerCell: "px-0",
        cell: "px-4 text-sm text-foreground tabular-nums",
        rowHover: "bg-muted",
      }}
      empty={<Empty text={own.empty} onClear={own.onClear} />}
      columns={columns()}
      renderHeaderCell={(title) => (
        <SortTitle column={own.columns[title.column]!} sort={own.sort} onChange={own.onSortChange} />
      )}
      {...rest}
    />
  );
}

/** A title that sorts by its column: up, then down, then not. One that cannot only says its name. */
function SortTitle(props: {
  column: DataTableColumn;
  sort: DataTableSort | null;
  onChange: (sort: DataTableSort | null) => void;
}) {
  const direction = () => (props.sort?.key === props.column.key ? props.sort.direction : null);
  const next = (): DataTableSort | null => {
    if (direction() === "descending") return null;
    return { key: props.column.key, direction: direction() ? "descending" : "ascending" };
  };
  const state = () => (direction() ? (direction() === "ascending" ? t("ui.ascending") : t("ui.descending")) : "");
  return (
    <Button
      disabled={!props.column.sortable}
      testID={`sort-${props.column.key}`}
      accessibilityLabel={t("ui.sortBy", { column: props.column.title ?? "", state: state() })}
      onPress={() => props.onChange(next())}
      class={`h-full flex-1 flex-row items-center gap-1 px-4 hover:bg-muted active:bg-secondary-active ${TINT} ${props.column.align === "end" ? "justify-end" : ""} ${FOCUS_RING}`}
    >
      <Label kind="note" tone={direction() ? "strong" : undefined}>
        {props.column.title}
      </Label>
      <If when={direction()}>
        <Icon name={direction() === "descending" ? "arrowDown" : "arrowUp"} size="sm" />
      </If>
    </Button>
  );
}
