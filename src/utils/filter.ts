export function filterByName<T extends { name: string }>(items: T[], query: string): T[] {
  const normalized = query.trim().toLocaleLowerCase("zh-CN");
  if (!normalized) {
    return items;
  }
  return items.filter((item) => item.name.toLocaleLowerCase("zh-CN").includes(normalized));
}
