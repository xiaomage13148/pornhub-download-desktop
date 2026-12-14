<template>
  <div class="empty">
    <svg aria-hidden="true" fill="none" height="100" viewBox="0 0 146 100" width="146">
      <ellipse cx="74" cy="88" fill="#ebf0fb" rx="57" ry="5"/>
      <path
          d="M15 34h9m-4.5-4.5v9M124 17h8m-4-4v8"
          stroke="#a6bdf8"
          stroke-linecap="round"
          stroke-width="2.5"
      />
      <circle cx="10" cy="64" fill="#bfd4ff" r="2.5"/>
      <rect
          fill="#dbe7ff"
          height="55"
          rx="9"
          stroke="#b5ccff"
          stroke-width="1.5"
          transform="rotate(-9 72 35)"
          width="80"
          x="32"
          y="8"
      />
      <rect fill="#fff" height="60" rx="9" stroke="#acc5fc" stroke-width="2" width="88" x="28" y="20"/>
      <rect fill="#eef4ff" height="46" rx="5" width="74" x="35" y="27"/>
      <path
          d="M35 62 51 48Q54 45 57 48L69 58 84 44Q87 41 90 44L109 62V68Q109 73 104 73H40Q35 73 35 68Z"
          fill="#d3e3ff"
      />
      <circle cx="69" cy="49" fill="#81a6fa" r="14"/>
      <path d="m66 42 10 7-10 7Z" fill="white"/>
      <circle cx="111" cy="69" fill="#285ee7" r="19" stroke="white" stroke-width="3"/>
      <path
          d="M111 60v14m-6-6 6 6 6-6m-12 10h12"
          stroke="white"
          stroke-linecap="round"
          stroke-linejoin="round"
          stroke-width="2.6"
      />
    </svg>
    <strong>{{ title }}</strong><span>{{ hint }}</span
  >
    <slot/>
  </div>
</template>
<script lang="ts" setup>
defineProps<{ title: string; hint: string }>()
</script>
