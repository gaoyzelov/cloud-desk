export function isBucketListUnavailable(code: string | null | undefined): boolean {
  return code === "ACCESS_DENIED" || code === "LIST_BUCKETS_UNSUPPORTED";
}

export function bucketNameError(name: string): string {
  if (name.length < 3 || name.length > 63) {
    return "Bucket 名称需为 3-63 个字符";
  }
  if (!/^[a-z0-9][a-z0-9.-]*[a-z0-9]$/.test(name)) {
    return "只能使用小写字母、数字、点或连字符，且首尾必须是字母或数字";
  }
  if (name.includes("..") || name.includes(".-") || name.includes("-.")) {
    return "Bucket 名称不能包含 ..、.- 或 -.";
  }
  return "";
}
