import { useDialog, useMessage } from "naive-ui";
import { ref } from "vue";
import { useRouter } from "vue-router";
import { asApiError } from "../services/tauri";
import { useBucketsStore } from "../stores/buckets";
import { useConnectionStore } from "../stores/connection";
import { useTransfersStore } from "../stores/transfers";
import { toMessage } from "../utils/errorMessages";

export function useBucketSwitch() {
  const router = useRouter();
  const message = useMessage();
  const dialog = useDialog();
  const buckets = useBucketsStore();
  const connection = useConnectionStore();
  const transfers = useTransfersStore();
  const opening = ref(false);

  async function doOpen(name: string, force: boolean) {
    opening.value = true;
    try {
      await buckets.open(name, force);
      message.success(`已切换到存储桶 ${name}`);
      await router.push("/files");
    } catch (cause) {
      const error = asApiError(cause);
      message.error(toMessage(error.code, error.message).title);
    } finally {
      opening.value = false;
    }
  }

  function openBucket(name: string) {
    if (opening.value) {
      return;
    }
    if (connection.summary?.bucket === name) {
      void router.push("/files");
      return;
    }
    if (transfers.counts.active > 0) {
      dialog.warning({
        title: "切换存储桶",
        content: `当前有 ${transfers.counts.active} 个传输任务，切换将取消这些任务。是否继续？`,
        positiveText: "取消任务并切换",
        negativeText: "返回",
        onPositiveClick: () => {
          void doOpen(name, true);
        },
      });
      return;
    }
    void doOpen(name, false);
  }

  return { opening, openBucket };
}
