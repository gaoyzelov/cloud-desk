import { createRouter, createWebHashHistory } from "vue-router";
import AboutView from "../views/AboutView.vue";
import BucketsView from "../views/BucketsView.vue";
import ConnectionsView from "../views/ConnectionsView.vue";
import FilesView from "../views/FilesView.vue";
import SettingsView from "../views/SettingsView.vue";
import TransfersView from "../views/TransfersView.vue";

const router = createRouter({
  history: createWebHashHistory(),
  routes: [
    { path: "/", redirect: "/files" },
    { path: "/files", name: "files", component: FilesView },
    { path: "/buckets", name: "buckets", component: BucketsView },
    { path: "/transfers", name: "transfers", component: TransfersView },
    { path: "/connections", name: "connections", component: ConnectionsView },
    { path: "/settings", name: "settings", component: SettingsView },
    { path: "/about", name: "about", component: AboutView },
  ],
});

export default router;
