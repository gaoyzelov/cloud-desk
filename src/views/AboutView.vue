<script setup lang="ts">
import { getVersion } from "@tauri-apps/api/app";
import { onMounted, ref } from "vue";
import BrandMark from "../components/BrandMark.vue";
import PageHeader from "../components/PageHeader.vue";
import {
  APP_AUTHOR,
  APP_DESCRIPTION,
  APP_LICENSE,
  APP_NAME_PARTS,
  TECH_STACK,
} from "../utils/appInfo";

const version = ref("0.1.0");
const copyrightYear = new Date().getFullYear();

onMounted(async () => {
  try {
    version.value = await getVersion();
  } catch {
    version.value = "0.1.0";
  }
});
</script>

<template>
  <section class="about-page page">
    <div class="about-shell">
      <PageHeader title="关于" subtitle="应用信息与开源许可" />

      <div class="panel about-card">
        <div class="about-brand">
          <BrandMark :size="56" />
          <div class="about-heading">
            <div class="about-name-row">
              <h2 class="about-name">
                <span class="about-name-cloud">{{ APP_NAME_PARTS[0] }}</span>
                <span class="about-name-desk">{{ APP_NAME_PARTS[1] }}</span>
              </h2>
              <span class="about-version">v{{ version }}</span>
            </div>
            <p class="about-description">{{ APP_DESCRIPTION }}</p>
          </div>
        </div>

        <dl class="about-facts">
          <div class="about-fact">
            <dt>技术栈</dt>
            <dd>{{ TECH_STACK }}</dd>
          </div>
          <div class="about-fact">
            <dt>作者</dt>
            <dd>{{ APP_AUTHOR }}</dd>
          </div>
          <div class="about-fact">
            <dt>开源协议</dt>
            <dd>{{ APP_LICENSE }}</dd>
          </div>
        </dl>

        <footer class="about-footer">
          <p class="about-note">
            访问密钥仅保存在 Windows 凭据管理器中，不会上传到任何第三方服务。
          </p>
          <p class="about-copyright">© {{ copyrightYear }} {{ APP_AUTHOR }}</p>
        </footer>
      </div>
    </div>
  </section>
</template>

<style scoped>
.about-shell {
  max-width: 720px;
  margin: 0 auto;
}

.about-card {
  padding: 28px;
}

.about-brand {
  display: flex;
  align-items: center;
  gap: 16px;
  min-width: 0;
}

.about-heading {
  min-width: 0;
}

.about-name-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 10px;
}

.about-name {
  display: flex;
  align-items: baseline;
  gap: 5px;
  margin: 0;
  font-size: var(--font-size-page);
  font-weight: 650;
  line-height: 1.2;
  letter-spacing: -0.01em;
}

/* Same split as the sidebar brand: the leading word carries the brand color. */
.about-name-cloud {
  color: var(--color-primary);
}

.about-name-desk {
  color: var(--color-text);
}

.about-version {
  padding: 1px 8px;
  color: var(--color-text-muted);
  font-family: var(--font-mono);
  font-size: var(--font-size-muted);
  background: var(--color-surface-muted);
  border: 1px solid var(--color-border);
  border-radius: 999px;
}

.about-description {
  margin: 6px 0 0;
  color: var(--color-text-muted);
  font-size: var(--font-size-body);
  line-height: 1.6;
}

.about-facts {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 12px;
  margin: 26px 0 0;
  padding: 0;
}

.about-fact {
  padding: 14px 16px;
  background: var(--color-surface-muted);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-md);
}

.about-fact dt {
  color: var(--color-text-muted);
  font-size: var(--font-size-muted);
}

.about-fact dd {
  margin: 4px 0 0;
  overflow-wrap: anywhere;
  font-size: var(--font-size-body);
  font-weight: 500;
}

.about-footer {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  justify-content: space-between;
  gap: 8px 20px;
  margin-top: 26px;
  padding-top: 16px;
  border-top: 1px solid var(--color-border);
}

.about-note {
  margin: 0;
  color: var(--color-text-muted);
  font-size: var(--font-size-muted);
  line-height: 1.6;
}

.about-copyright {
  margin: 0;
  color: var(--color-text-muted);
  font-size: var(--font-size-muted);
  white-space: nowrap;
}

/* Below this width the three fact cards would be too narrow to read. */
@media (max-width: 720px) {
  .about-facts {
    grid-template-columns: 1fr;
    gap: 8px;
  }
}

@media (max-width: 560px) {
  .about-card {
    padding: 20px 16px;
  }

  .about-facts,
  .about-footer {
    margin-top: 20px;
  }

  .about-footer {
    flex-direction: column;
  }

  .about-copyright {
    white-space: normal;
  }
}
</style>
