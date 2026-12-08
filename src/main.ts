import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { confirm } from "@tauri-apps/plugin-dialog";
import { createApp } from "vue";
import { createPinia } from "pinia";
import App from "./App.vue";
import router from "./router";
import { api } from "./services/tauri";
import { useConnectionStore } from "./stores/connection";
import { useNetworkStore } from "./stores/network";
import { useTransfersStore } from "./stores/transfers";
import { shouldConfirmExit } from "./utils/guards";
import "./styles/tokens.css";
import "./styles/global.css";

const app = createApp(App);
const pinia = createPinia();

app.use(pinia);
app.use(router);
app.mount("#app");

const connection = useConnectionStore(pinia);
const transfers = useTransfersStore(pinia);
const network = useNetworkStore(pinia);
network.init();
void transfers.init();

type AppWindow = ReturnType<typeof getCurrentWindow>;

let quitting = false;

async function requestQuit(appWindow: AppWindow) {
  if (quitting) {
    return;
  }
  quitting = true;
  try {
    if (shouldConfirmExit(transfers.tasks)) {
      const confirmed = await confirm("仍有文件正在传输，退出将终止这些任务，是否继续？", {
        title: "退出 CloudDesk",
        kind: "warning",
        okLabel: "退出",
        cancelLabel: "取消",
      });
      if (!confirmed) {
        return;
      }
    }
    await appWindow.destroy();
  } finally {
    quitting = false;
  }
}

async function installCloseGuard() {
  try {
    const appWindow = getCurrentWindow();
    await appWindow.onCloseRequested(async (event) => {
      // Prevent the default close first: the settings lookup is async and the
      // window would otherwise be gone before the decision is made.
      event.preventDefault();
      const settings = await api.getAppSettings().catch(() => null);
      // Match the backend default: a failed read should not turn close into
      // quit and terminate running transfers.
      if (settings?.closeToTray ?? true) {
        await appWindow.hide();
        return;
      }
      await requestQuit(appWindow);
    });
    // The tray icon's "退出 CloudDesk" menu item shows the window first, so
    // the transfer confirmation can be seen, then triggers this quit flow.
    await listen("app://quit-requested", () => {
      void requestQuit(appWindow);
    });
  } catch {
    // Closing the window is still possible when the guard is unavailable (e.g. in a browser).
  }
}

void installCloseGuard();

void connection.bootstrap().then(() => {
  const hash = window.location.hash;
  const atRoot = hash === "" || hash === "#/" || hash === "#/files";
  if (!atRoot) {
    return;
  }
  if (!connection.isConnected) {
    void router.replace("/connections");
  } else if (!connection.summary?.bucket) {
    void router.replace("/buckets");
  }
});
