import mpegts from "mpegts.js";
import type {
  PreviewCommand,
  PreviewContext,
  PreviewFile,
  PreviewInstance,
  PreviewPlugin,
} from "@open-file-viewer/core";
import { isMpegtsVideo } from "../utils/preview";

interface MediaSource {
  url: string;
  revoke: boolean;
}

function resolveMediaSource(file: PreviewFile): MediaSource {
  if (typeof file.url === "string" && file.url) {
    return { url: file.url, revoke: false };
  }
  const source = file.source;
  if (typeof source === "string") {
    return { url: source, revoke: false };
  }
  if (source instanceof Blob) {
    return { url: URL.createObjectURL(source), revoke: true };
  }
  if (source instanceof ArrayBuffer) {
    return { url: URL.createObjectURL(new Blob([source])), revoke: true };
  }
  return { url: "", revoke: false };
}

function isTransform(command: PreviewCommand): boolean {
  return (
    command === "zoom-in" ||
    command === "zoom-out" ||
    command === "zoom-reset" ||
    command === "rotate-right" ||
    command === "rotate-left"
  );
}

/**
 * The stock video plugin loads `mpegts.js` through a runtime bare specifier,
 * which neither Vite nor the Tauri bundle can resolve. Register this plugin
 * ahead of it so FLV clips play through the statically bundled player.
 */
export function mpegtsVideoPlugin(): PreviewPlugin {
  return {
    name: "mpegts-video",
    match(file: PreviewFile) {
      return isMpegtsVideo(file.extension, file.mimeType);
    },
    render(ctx: PreviewContext): PreviewInstance {
      const source = resolveMediaSource(ctx.file);
      const container = document.createElement("div");
      container.className = "ofv-video-container";
      const stage = document.createElement("div");
      stage.className = "ofv-video-stage";
      const video = document.createElement("video");
      video.className = "ofv-media";
      video.controls = true;
      video.playsInline = true;
      video.preload = "metadata";
      video.style.objectFit = ctx.options.fit === "cover" ? "cover" : "contain";
      stage.append(video);
      container.append(stage);
      ctx.viewport.classList.add("ofv-center");
      ctx.viewport.append(container);

      let scale = 1;
      let rotation = 0;
      let available = true;
      const applyTransform = () => {
        video.style.transformOrigin = "center";
        video.style.transform = `scale(${scale}) rotate(${rotation}deg)`;
        ctx.toolbar?.setZoom(available ? scale : undefined);
      };
      applyTransform();

      let player: ReturnType<typeof mpegts.createPlayer> | null = null;
      let failed = false;
      const stopPlayer = () => {
        const current = player;
        player = null;
        if (!current) {
          return;
        }
        // A partially torn-down player may throw from any of these; each call
        // is isolated so destroy() always runs.
        for (const step of [
          () => current.pause(),
          () => current.unload(),
          () => current.detachMediaElement(),
          () => current.destroy(),
        ]) {
          try {
            step();
          } catch {
            // The player may already be torn down after a media error.
          }
        }
      };

      const showFallback = (reason: string) => {
        if (failed) {
          return;
        }
        failed = true;
        available = false;
        ctx.toolbar?.refreshCommandSupport();
        try {
          video.pause();
        } catch {
          // The media element may already be detached.
        }
        const fallback = document.createElement("div");
        fallback.className = "ofv-fallback";
        const title = document.createElement("strong");
        title.textContent = "当前环境无法播放该视频";
        const meta = document.createElement("span");
        meta.textContent = `${reason}，请下载后使用本地播放器打开 ${ctx.file.name}`;
        const download = document.createElement("a");
        download.href = source.url;
        download.download = ctx.file.name;
        download.textContent = "下载视频";
        fallback.append(title, meta, download);
        stage.replaceChildren(fallback);
        // Tear down outside the player's own event dispatch; destroying it
        // synchronously from the ERROR handler makes mpegts emit on a null
        // emitter.
        setTimeout(stopPlayer, 0);
      };

      if (!source.url) {
        showFallback("未找到视频地址");
      } else if (!mpegts.isSupported()) {
        showFallback("当前环境不支持流媒体播放");
      } else {
        try {
          player = mpegts.createPlayer({
            type: "flv",
            url: source.url,
            isLive: false,
          });
          player.attachMediaElement(video);
          player.on(mpegts.Events.ERROR, () => showFallback("视频解码失败"));
          player.load();
        } catch {
          showFallback("视频加载失败");
        }
      }

      return {
        canCommand(command: PreviewCommand) {
          return available && isTransform(command);
        },
        command(command: PreviewCommand) {
          if (!available || !isTransform(command)) {
            return false;
          }
          if (command === "zoom-in") {
            scale = Math.min(4, Number((scale + 0.25).toFixed(2)));
          } else if (command === "zoom-out") {
            scale = Math.max(0.25, Number((scale - 0.25).toFixed(2)));
          } else if (command === "zoom-reset") {
            scale = 1;
            rotation = 0;
          } else if (command === "rotate-right") {
            rotation += 90;
          } else {
            rotation -= 90;
          }
          applyTransform();
          return true;
        },
        destroy() {
          stopPlayer();
          try {
            video.pause();
          } catch {
            // The media element may already be detached.
          }
          ctx.viewport.classList.remove("ofv-center");
          container.remove();
          if (source.revoke) {
            URL.revokeObjectURL(source.url);
          }
        },
      };
    },
  };
}
