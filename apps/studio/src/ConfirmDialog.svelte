<script lang="ts">
  import { dialog } from "./dialog.svelte";
  /** Opens as a modal so focus is held here and returns to where it was. */
  function modal(node: HTMLDialogElement) {
    node.showModal();
    return { destroy: () => node.close() };
  }
</script>

{#if dialog.current}
  {@const question = dialog.current}
  <dialog
    use:modal
    class="confirm"
    aria-labelledby="confirm-title"
    aria-describedby="confirm-body"
    oncancel={(e) => {
      e.preventDefault();
      question.answer(false);
    }}
  >
    <h2 id="confirm-title">{question.title}</h2>
    <p id="confirm-body">{question.body}</p>
    <div class="confirm-actions">
      <!-- Cancel is first, so Enter on a fresh dialog never goes ahead. -->
      <button class="secondary" type="button" onclick={() => question.answer(false)}>Cancel</button>
      <button class="primary" class:danger={question.danger} type="button" onclick={() => question.answer(true)}>{question.action}</button>
    </div>
  </dialog>
{/if}

<style>
  .confirm {
    width: min(420px, calc(100vw - 32px));
    padding: 22px;
    border: 1px solid var(--line);
    border-radius: 14px;
    background: var(--surface);
    color: var(--ink);
    box-shadow: 0 24px 64px #0004;
  }
  .confirm::backdrop {
    background: #0006;
  }
  h2 {
    margin: 0 0 8px;
    font-size: var(--t-lg);
  }
  p {
    margin: 0;
    color: var(--muted);
    line-height: 1.5;
  }
  .confirm-actions {
    display: flex;
    justify-content: flex-end;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 20px;
  }
  :global(.studio) .confirm-actions button {
    min-width: 96px;
  }
  :global(.studio) .confirm-actions button.primary {
    min-height: 34px;
    padding: 0 16px;
    border-radius: 8px;
  }
  :global(.studio) .confirm-actions button.primary.danger {
    background: #b3261e;
    border-color: #b3261e;
    color: #fff;
  }
</style>
