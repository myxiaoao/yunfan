// Rows to compare, with columns to sort by.
import { split, Text, View, type JSX } from "nsh";
import {
  Button,
  DataTable,
  type DataTableCell,
  type DataTableColumn,
  type DataTableProps,
  type DataTableSort,
} from "nsh/base";
import { t } from "../i18n";
import { FOCUS_RING } from "./button";
import { Icon } from "./icon";
import { Label } from "./label";
import { Empty } from "./layout";
import { TINT } from "./motion";
import { WayMark, type Way } from "./way";

export type { DataTableColumn, DataTableContextMenu, DataTableSort } from "nsh/base";

export function Table(
  props: Omit<DataTableProps, "class" | "classes" | "empty" | "columns" | "sort" | "onSortChange"> & {
    accessibilityLabel: string;
    empty: string;
    /** For a search that found nothing. */
    onClear?: () => void;
    columns: DataTableColumn[];
    /** By column, the part of its text that is said by the way. */
    faint?: Record<string, RegExp>;
    /** By column, the way whose mark stands before the text, for a row. */
    marks?: Record<string, (row: number) => Way>;
    /** By column, what its cells have in the place of text, for a row. */
    cells?: Record<string, (row: number) => JSX.Element>;
    sort: DataTableSort | null;
    onSortChange: (sort: DataTableSort | null) => void;
  },
) {
  const [own, rest] = split(props, ["empty", "onClear", "columns", "faint", "marks", "cells", "sort", "onSortChange"]);
  // The table's own sort button has no name for screen readers, and is a small target.
  const columns = () =>
    own.columns.map((column) => {
      const cell = own.cells?.[column.key];
      const part = own.faint?.[column.key];
      const mark = own.marks?.[column.key];
      const text = (value: DataTableCell) => <Partly text={value.text} faint={part ?? NEVER} />;
      const marked = (value: DataTableCell) => (
        <View class="w-full min-w-0 flex-row items-center gap-2">
          <WayMark of={mark!(value.row)} />
          {text(value)}
        </View>
      );
      const renderCell = cell ? (value: DataTableCell) => cell(value.row) : mark ? marked : part && text;
      return { ...column, sortable: false, ...(renderCell ? { renderCell } : {}) };
    });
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
        // A title is still there for a moment after its column went.
        <If when={own.columns[title.column]}>
          {(column) => <SortTitle column={column()} sort={own.sort} onChange={own.onSortChange} />}
        </If>
      )}
      {...rest}
    />
  );
}

/** Matches nothing. */
const NEVER = /(?!)/;

/** A text on one line, a part of which is fainter. */
function Partly(props: { text: string; faint: RegExp }) {
  const at = () => props.faint.exec(props.text);
  const from = () => at()?.index ?? props.text.length;
  const to = () => from() + (at()?.[0].length ?? 0);
  return (
    <Text class="min-w-0 shrink truncate text-sm text-foreground tabular-nums">
      {props.text.slice(0, from())}
      <Text class="text-muted-foreground">{props.text.slice(from(), to())}</Text>
      {props.text.slice(to())}
    </Text>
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
