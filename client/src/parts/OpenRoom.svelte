<script lang="ts">
  // A pop-up over the list of games, when a room can't be opened right away: it
  // asks for the player's name, or says what went wrong.
  import { untrack } from "svelte";

  let {
    game,
    nickname,
    error,
    askName,
    busy,
    onOpen,
    onClose,
  }: {
    game: string;
    nickname: string;
    /** Why the room couldn't be opened, if it was tried. */
    error: string;
    /** Whether a name is what's missing. If not, trying again is all there is to do. */
    askName: boolean;
    busy: boolean;
    onOpen: (nickname: string) => void;
    onClose: () => void;
  } = $props();

  // Typed here, and only used once it's sent: closing the pop-up forgets it.
  let typed = $state(untrack(() => nickname));
  let dialog: HTMLDialogElement;

  const show = (element: HTMLDialogElement) => element.showModal();

  function submit(e: SubmitEvent) {
    e.preventDefault();
    onOpen(typed.trim());
  }
</script>

<!-- The form covers the whole dialog, so a press on the dialog itself is one outside the form. -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<dialog
  bind:this={dialog}
  aria-labelledby="open-room-title"
  onclose={onClose}
  onmousedown={(e) => e.target === dialog && dialog.close()}
  {@attach show}
>
  <form class="paper" onsubmit={submit}>
    <p class="eyebrow">A room for {game}</p>
    {#if askName}
      <h2 id="open-room-title">What should we call you?</h2>
      <input
        class="input"
        aria-labelledby="open-room-title"
        aria-describedby="open-room-note"
        bind:value={typed}
        maxlength="24"
        autocomplete="nickname"
      />
      <p id="open-room-note" class="muted">It's the name the others in the room will see.</p>
    {:else}
      <h2 id="open-room-title">The room couldn't be opened</h2>
    {/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <button class="btn primary big" type="submit" disabled={busy || (askName && !typed.trim())}>
      {busy ? "Opening…" : askName ? "Open a room" : "Try again"}
    </button>
    <button class="link" type="button" onclick={() => dialog.close()}>Not now</button>
  </form>
</dialog>

<style>
  dialog {
    width: min(25rem, 100vw - 2rem);
    max-width: none;
    padding: 0;
    border: 0;
    background: none;
    overflow: visible;
    animation: pop 0.25s both;
  }
  dialog::backdrop {
    background: rgba(4, 16, 10, 0.6);
  }
  form {
    display: grid;
    gap: 0.8rem;
    padding: 2rem 1.9rem 1.6rem;
    text-align: center;
  }
  h2 {
    margin-top: -0.4rem;
    font-size: 1.7rem;
  }
  .muted {
    font-size: 0.9rem;
  }
  .btn {
    margin-top: 0.4rem;
  }
  .link {
    justify-self: center;
    font-size: 0.9rem;
    color: var(--ink-2);
  }
</style>
