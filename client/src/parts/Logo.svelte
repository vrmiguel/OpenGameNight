<script lang="ts">
  import logo from "./logo.svg";
  import small from "./logo-small.svg";

  let { size = 40 }: { size?: number } = $props();
</script>

<span
  class="logo"
  aria-hidden="true"
  style:width="{size}px"
  style:height="{size}px"
  style:mask-image={`url("${size < 44 ? small : logo}")`}
></span>

<style>
  .logo {
    display: inline-block;
    flex: none;
    background: var(--logo, #c9342f);
    mask-size: contain;
  }
</style>
