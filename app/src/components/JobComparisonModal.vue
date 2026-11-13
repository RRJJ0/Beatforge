<script setup lang="ts">
import { computed } from 'vue'
import { NCard, NModal, NTag } from 'naive-ui'
import { useI18n } from '@/i18n'
import type { BeatmapStatistics, BeatmapTimeAnalysis, GenerationJob } from '@/types'

const props = defineProps<{
  show: boolean
  source?: GenerationJob
  target?: GenerationJob
}>()
const emit = defineEmits<{ 'update:show': [value: boolean] }>()
const { t } = useI18n()
const pair = computed(() => [props.source, props.target])
const sharedMaximum = computed(() =>
  pair.value
    .flatMap((job) => validatedMaps(job).flatMap((map) => map.distribution))
    .reduce((maximum, bin) => Math.max(maximum, bin.objectCount), 1),
)

function objects(stats?: BeatmapStatistics | null) {
  return stats ? stats.circleCount + stats.sliderCount + stats.spinnerCount : null
}

function elapsed(job?: GenerationJob) {
  const seconds = job?.provenance?.timing.elapsed_seconds
  return seconds == null ? '—' : `${seconds.toFixed(1)} s`
}

function vram(job?: GenerationJob) {
  const mb = job?.provenance?.runtime.peak_gpu_memory_mb
  return mb == null ? '—' : `${mb.toFixed(0)} MB`
}

function validatedMaps(job?: GenerationJob): BeatmapTimeAnalysis[] {
  return job?.validationReport?.timeAnalysis?.filter((item) => item.stage === 'validated') ?? []
}

function warningCount(job?: GenerationJob) {
  return job?.validationReport?.issues.filter((item) => item.severity === 'warning').length ?? null
}

function binHeight(count: number) {
  return `${Math.max(5, (count / sharedMaximum.value) * 100)}%`
}

function time(ms: number) {
  const seconds = Math.floor(ms / 1000)
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}`
}
</script>

<template>
  <NModal :show="show" @update:show="emit('update:show', $event)">
    <NCard
      class="comparison-modal"
      :title="t('history.compareResults')"
      closable
      @close="emit('update:show', false)"
    >
      <p class="comparison-note">{{ t('history.compareNote') }}</p>
      <div class="comparison-grid">
        <section v-for="(job, index) in pair" :key="job?.id ?? index" class="comparison-side">
          <h3>{{ index === 0 ? t('history.sourceJob') : t('history.comparisonJob') }}</h3>
          <template v-if="job">
            <strong>{{ job.title }} · {{ job.artist }}</strong>
            <span class="comparison-id">{{ job.id }}</span>
            <NTag size="small">{{ job.model }}</NTag>
            <NTag v-if="job.lora" size="small" type="info">LoRA: {{ job.lora }}</NTag>
            <NTag size="small" :type="job.status === 'completed' ? 'success' : 'warning'">
              {{ t(`status.${job.status}` as 'status.completed') }}
            </NTag>
            <dl>
              <div>
                <dt>{{ t('history.elapsed') }}</dt>
                <dd>{{ elapsed(job) }}</dd>
              </div>
              <div>
                <dt>{{ t('history.peakVram') }}</dt>
                <dd>{{ vram(job) }}</dd>
              </div>
              <div>
                <dt>{{ t('history.objects') }}</dt>
                <dd>{{ objects(job.validationReport?.statistics) ?? '—' }}</dd>
              </div>
              <div>
                <dt>{{ t('history.warnings') }}</dt>
                <dd>{{ warningCount(job) ?? '—' }}</dd>
              </div>
            </dl>
            <p v-if="job.errorMessage" class="comparison-error">{{ job.errorMessage }}</p>
            <p v-else-if="job.status !== 'completed'">{{ t('history.comparisonPending') }}</p>
            <div
              v-for="analysis in validatedMaps(job)"
              :key="analysis.beatmap"
              class="comparison-map"
            >
              <strong>{{ analysis.beatmap }}</strong>
              <small v-if="analysis.distribution.length">
                {{ time(analysis.distribution[0]!.startMs) }}–{{
                  time(analysis.distribution.at(-1)!.endMs)
                }}
                · {{ t('history.binWidth', { seconds: Math.round(analysis.binWidthMs / 1000) }) }}
              </small>
              <div class="comparison-bins" :aria-label="t('jobs.distribution')">
                <span
                  v-for="bin in analysis.distribution"
                  :key="bin.startMs"
                  :style="{ height: binHeight(bin.objectCount) }"
                  :title="`${time(bin.startMs)}–${time(bin.endMs)}: ${bin.objectCount}`"
                />
              </div>
              <small
                >{{ t('history.gapCount', { count: analysis.longGapCount }) }} ·
                {{ t('history.clusterCount', { count: analysis.simultaneousClusterCount }) }}</small
              >
            </div>
            <ul
              v-if="job.validationReport?.issues.some((issue) => issue.severity === 'warning')"
              class="comparison-warnings"
            >
              <li
                v-for="(issue, issueIndex) in job.validationReport.issues.filter(
                  (item) => item.severity === 'warning',
                )"
                :key="issueIndex"
              >
                {{ issue.message }}
              </li>
            </ul>
          </template>
          <p v-else>{{ t('history.sourceMissing') }}</p>
        </section>
      </div>
    </NCard>
  </NModal>
</template>

<style scoped>
.comparison-modal {
  width: min(960px, 94vw);
}
.comparison-note {
  margin: 0 0 16px;
  color: #9aa2b2;
  font-size: 12px;
}
.comparison-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 14px;
}
.comparison-side {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 7px;
  min-width: 0;
  padding: 15px;
  border: 1px solid rgba(127, 127, 127, 0.2);
  border-radius: 10px;
}
.comparison-side h3 {
  margin: 0 0 4px;
  font-size: 14px;
}
.comparison-id {
  color: #858da0;
  font-size: 10px;
}
.comparison-side dl {
  width: 100%;
  margin: 10px 0;
}
.comparison-side dl div {
  display: flex;
  justify-content: space-between;
  gap: 10px;
  margin: 5px 0;
}
.comparison-side dt {
  color: #9aa2b2;
}
.comparison-side dd {
  margin: 0;
}
.comparison-map {
  width: 100%;
  margin-top: 8px;
}
.comparison-bins {
  display: flex;
  align-items: end;
  gap: 2px;
  height: 32px;
  margin: 6px 0;
  overflow: hidden;
}
.comparison-bins span {
  flex: 1 0 2px;
  max-width: 12px;
  min-width: 2px;
  background: #ff66aa;
}
.comparison-warnings {
  max-height: 130px;
  overflow: auto;
  padding-left: 18px;
  color: #f2bb74;
  font-size: 11px;
}
.comparison-error {
  color: #d03050;
}
@media (max-width: 650px) {
  .comparison-grid {
    grid-template-columns: 1fr;
  }
}
</style>
