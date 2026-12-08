export interface UiMessage {
  title: string;
  advice: string;
}

const MESSAGES: Record<string, UiMessage> = {
  INVALID_CONFIG: {
    title: "配置无效",
    advice: "请检查服务地址、Region 与访问密钥",
  },
  NETWORK_UNREACHABLE: {
    title: "无法连接服务器，请检查地址与网络",
    advice: "确认 Endpoint 可从本机访问，并检查代理或防火墙设置",
  },
  TLS_ERROR: {
    title: "安全连接失败",
    advice: "检查服务端证书是否有效，或联系管理员确认 TLS 配置",
  },
  AUTH_FAILED: {
    title: "连接验证失败",
    advice: "检查访问密钥、区域和时间同步",
  },
  CLOCK_SKEW: {
    title: "本机时间与服务器相差过大",
    advice: "请校准系统时间后重试",
  },
  ACCESS_DENIED: {
    title: "没有访问权限",
    advice: "请检查存储桶权限配置与账号策略",
  },
  BUCKET_NOT_FOUND_OR_HIDDEN: {
    title: "存储桶不存在或不可见",
    advice: "确认 Bucket 名称，并检查账号是否有访问权限",
  },
  BUCKET_ALREADY_EXISTS: {
    title: "存储桶名称已被占用",
    advice: "请更换一个 Bucket 名称后重试",
  },
  BUCKET_NOT_EMPTY: {
    title: "存储桶不为空",
    advice: "请先删除桶内所有文件，再删除存储桶",
  },
  OBJECT_NOT_FOUND: {
    title: "文件不存在",
    advice: "刷新文件列表后重试",
  },
  DIRECTORY_NOT_EMPTY: {
    title: "目录不为空",
    advice: "请先删除目录中的文件",
  },
  OBJECT_ARCHIVED: {
    title: "对象处于归档状态",
    advice: "请先在 OSS 控制台解冻后再操作",
  },
  OBJECT_CONFLICT: {
    title: "同名对象已存在",
    advice: "请选择跳过或明确确认覆盖",
  },
  LOCAL_PERMISSION_DENIED: {
    title: "本地文件访问被拒绝",
    advice: "请选择有写入权限的目录",
  },
  LOCAL_PATH_INVALID: {
    title: "本地文件路径无效",
    advice: "请重新选择文件",
  },
  LOCAL_DISK_FULL: {
    title: "本地磁盘空间不足",
    advice: "清理磁盘空间后重试",
  },
  CANCELLED: {
    title: "已取消传输",
    advice: "可从传输列表重新发起",
  },
  TRANSFER_FAILED: {
    title: "传输失败",
    advice: "检查网络后从传输列表重试",
  },
  PREVIEW_UNSUPPORTED: {
    title: "暂不支持预览此文件",
    advice: "请下载后使用本地应用查看",
  },
  PREVIEW_TOO_LARGE: {
    title: "文件较大，暂不支持在线预览",
    advice: "请下载后查看",
  },
  INTERNAL_ERROR: {
    title: "操作失败",
    advice: "请重试；如问题持续，请检查应用日志",
  },
  CONFIG_DB_ERROR: {
    title: "本地配置数据库访问失败",
    advice: "请重启应用；如问题持续，请检查配置目录权限",
  },
  LIST_BUCKETS_UNSUPPORTED: {
    title: "当前服务不支持列举存储桶",
    advice: "请手动输入 Bucket 名称",
  },
  TASKS_ACTIVE: {
    title: "当前有传输任务",
    advice: "请完成或取消传输后再切换连接",
  },
};

export function toMessage(code: string | null | undefined, fallback: string): UiMessage {
  if (code && MESSAGES[code]) {
    return MESSAGES[code];
  }
  return { title: fallback, advice: "" };
}
