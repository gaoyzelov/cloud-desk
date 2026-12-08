<script setup lang="ts">
import {
  File,
  FileArchive,
  FileAudio,
  FileCode,
  FileImage,
  FileSpreadsheet,
  FileText,
  FileVideo,
  Folder,
  Mail,
  Presentation,
  type LucideIcon,
} from "@lucide/vue";
import { computed } from "vue";

const props = withDefaults(
  defineProps<{
    name: string;
    kind?: "file" | "directory";
    size?: number;
  }>(),
  {
    kind: "file",
    size: 18,
  },
);

type FileCategory =
  | "folder"
  | "image"
  | "pdf"
  | "sheet"
  | "slides"
  | "archive"
  | "video"
  | "audio"
  | "mail"
  | "code"
  | "text";

const imageExtensions = new Set(["png", "jpg", "jpeg", "webp", "gif", "bmp", "avif"]);
const sheetExtensions = new Set(["xls", "xlsx", "csv", "tsv", "ods"]);
const slideExtensions = new Set(["ppt", "pptx", "odp", "key"]);
const archiveExtensions = new Set(["zip", "tar", "gz", "tgz", "bz2", "xz", "7z", "rar"]);
const videoExtensions = new Set([
  "mp4",
  "webm",
  "mov",
  "m4v",
  "ogv",
  "mpg",
  "mpeg",
  "mkv",
  "flv",
  "avi",
]);
const audioExtensions = new Set(["mp3", "wav", "ogg", "oga", "m4a", "flac", "opus"]);
const mailExtensions = new Set(["eml", "msg", "mbox"]);
const codeExtensions = new Set([
  "js",
  "mjs",
  "cjs",
  "ts",
  "tsx",
  "jsx",
  "vue",
  "svelte",
  "css",
  "scss",
  "less",
  "py",
  "go",
  "rs",
  "java",
  "kt",
  "c",
  "cpp",
  "cs",
  "php",
  "rb",
  "swift",
  "scala",
  "lua",
  "r",
  "dart",
  "sh",
  "ps1",
  "sql",
  "json",
  "yaml",
  "yml",
  "toml",
  "xml",
  "html",
]);
const textExtensions = new Set(["txt", "md", "markdown", "log"]);

function extensionOf(name: string): string {
  const dot = name.lastIndexOf(".");
  return dot >= 0 ? name.slice(dot + 1).toLowerCase() : "";
}

const category = computed<FileCategory>(() => {
  if (props.kind === "directory") {
    return "folder";
  }
  const extension = extensionOf(props.name);
  if (imageExtensions.has(extension)) {
    return "image";
  }
  if (extension === "pdf") {
    return "pdf";
  }
  if (sheetExtensions.has(extension)) {
    return "sheet";
  }
  if (slideExtensions.has(extension)) {
    return "slides";
  }
  if (archiveExtensions.has(extension)) {
    return "archive";
  }
  if (videoExtensions.has(extension)) {
    return "video";
  }
  if (audioExtensions.has(extension)) {
    return "audio";
  }
  if (mailExtensions.has(extension)) {
    return "mail";
  }
  if (codeExtensions.has(extension)) {
    return "code";
  }
  if (textExtensions.has(extension)) {
    return "text";
  }
  return "text";
});

const icon = computed<LucideIcon>(() => {
  switch (category.value) {
    case "folder":
      return Folder;
    case "image":
      return FileImage;
    case "pdf":
      return FileText;
    case "sheet":
      return FileSpreadsheet;
    case "slides":
      return Presentation;
    case "archive":
      return FileArchive;
    case "video":
      return FileVideo;
    case "audio":
      return FileAudio;
    case "mail":
      return Mail;
    case "code":
      return FileCode;
    default:
      return File;
  }
});
</script>

<template>
  <component :is="icon" class="file-type-icon" :class="category" :size="size" aria-hidden="true" />
</template>

<style scoped>
.file-type-icon {
  flex: none;
  color: var(--color-text-muted);
}

.file-type-icon.folder {
  color: var(--color-warning);
}

.file-type-icon.image,
.file-type-icon.code,
.file-type-icon.slides {
  color: var(--color-primary);
}

.file-type-icon.pdf,
.file-type-icon.video {
  color: var(--color-danger);
}

.file-type-icon.sheet,
.file-type-icon.audio {
  color: var(--color-success);
}

.file-type-icon.archive,
.file-type-icon.mail,
.file-type-icon.text {
  color: var(--color-text-muted);
}
</style>
