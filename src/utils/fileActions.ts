import { Download, Eye, FolderOpen, Info, Trash2 } from "@lucide/vue";
import type { DropdownOption } from "naive-ui";
import { h } from "vue";
import type { FileEntry } from "../types/contracts";

export type FileActionKey = "open" | "preview" | "download" | "details" | "delete";

export function fileActionOptions(entry: FileEntry): DropdownOption[] {
  if (entry.kind === "directory") {
    return [
      { label: "打开", key: "open", icon: () => h(FolderOpen, { size: 14 }) },
      { label: "查看详情", key: "details", icon: () => h(Info, { size: 14 }) },
      {
        label: "删除",
        key: "delete",
        icon: () => h(Trash2, { size: 14 }),
        props: { style: { color: "var(--color-danger)" } },
      },
    ];
  }
  return [
    { label: "预览", key: "preview", icon: () => h(Eye, { size: 14 }) },
    { label: "下载", key: "download", icon: () => h(Download, { size: 14 }) },
    { label: "查看详情", key: "details", icon: () => h(Info, { size: 14 }) },
    {
      label: "删除",
      key: "delete",
      icon: () => h(Trash2, { size: 14 }),
      props: { style: { color: "var(--color-danger)" } },
    },
  ];
}
