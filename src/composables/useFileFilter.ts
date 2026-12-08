import { inject, provide, ref, type InjectionKey, type Ref } from "vue";

const fileFilterKey: InjectionKey<Ref<string>> = Symbol("clouddesk.file-filter");

export function provideFileFilter(): Ref<string> {
  const filter = ref("");
  provide(fileFilterKey, filter);
  return filter;
}

export function useFileFilter(): Ref<string> {
  return inject(fileFilterKey, ref(""));
}
