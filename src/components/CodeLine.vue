<script setup lang="ts">
import { computed } from 'vue'
import { tokenizeCodeLine } from '../utils/syntaxHighlight'

const props = defineProps<{
  content: string
  filePath?: string
}>()

const tokens = computed(() => tokenizeCodeLine(props.content, props.filePath))
</script>

<template>
  <span class="syntax-line">
    <template v-for="(tok, idx) in tokens" :key="idx">
      <span v-if="tok.kind !== 'plain'" :class="`tok-${tok.kind}`">{{ tok.text }}</span>
      <template v-else>{{ tok.text }}</template>
    </template>
  </span>
</template>
