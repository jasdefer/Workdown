<!--
  The dialog that confirms deleting an item, and holds the two choices
  a deletion has: per link field, whether the items pointing here are
  kept or deleted along (and everything below them), and whether the
  items that are kept lose their references or hold them as broken
  links. Each choice is a pair of radio buttons that stays in place
  whatever is picked, so both answers can be read before one is taken.

  It shows what the server says the deletion would do
  (`GET /api/items/:id/deletion` with the current choices) and asks
  again whenever a choice changes, so the list and the number on the
  button are the deletion's own and not a guess made here. Confirming
  sends the same choices to `DELETE /api/items/:id`.

  Centered in the shared `ModalDialog` chrome (form size). The
  decisions and the wording live in `itemDeletion.ts` (unit-tested).
  The host unmounts it from `oncancel` or `ondeleted`.
-->
<script lang="ts">
	import { api } from '$lib/api/client';
	import type { ItemDeletion } from '$lib/api/generated/ItemDeletion';
	import { schemaStore } from '$lib/stores/schema.svelte';
	import { timerStore } from '$lib/stores/timer.svelte';
	import ModalDialog from '$lib/ui/ModalDialog.svelte';
	import { pluralize } from '$lib/views/format';
	import { prettifyId } from '$lib/views/prettify';
	import {
		cascadeRows,
		confirmLabel,
		DEFAULT_CHOICES,
		deletedBelow,
		deletionQuery,
		hasReferences,
		rememberReferrers,
		mentionPlace,
		timerBlock,
		withCascade,
		type DeletionChoices,
		type SeenReferrers
	} from './itemDeletion';

	interface Props {
		itemId: string;
		oncancel: () => void;
		/** Called once the item is gone, with what the deletion did. */
		ondeleted: (deletion: ItemDeletion) => void;
	}

	let { itemId, oncancel, ondeleted }: Props = $props();

	let choices = $state<DeletionChoices>(DEFAULT_CHOICES);
	// The server's answer for the current choices; the previous answer
	// stays on screen while the next one is on its way.
	let deletion = $state<ItemDeletion | null>(null);
	// Who pointed through each field before it was cascaded: the rows
	// keep their names from here.
	let seen = $state<SeenReferrers>({});
	let error = $state<string | null>(null);
	let deleting = $state(false);
	// Answers can arrive out of order when a box is ticked twice quickly;
	// only the latest question's answer is shown.
	let latestQuestion = 0;

	$effect(() => {
		const query = deletionQuery(choices);
		latestQuestion += 1;
		const question = latestQuestion;
		void api.getItemDeletion(itemId, query).then((result) => {
			if (question !== latestQuestion) return;
			if (result.data !== undefined) {
				deletion = result.data;
				seen = rememberReferrers(seen, result.data, choices);
				error = null;
			} else {
				error = result.error ?? 'Failed to read what the deletion would do.';
			}
		});
	});

	const linkFields = $derived(
		schemaStore.fields
			.filter((field) => field.field_type === 'link' || field.field_type === 'links')
			.map((field) => field.name)
	);
	const rows = $derived(cascadeRows(linkFields, seen, choices));
	const below = $derived(deletion === null ? [] : deletedBelow(deletion, rows));
	const blocked = $derived(
		deletion === null ? null : timerBlock(deletion, timerStore.runningItemId)
	);

	function names(ids: readonly string[]): string {
		return ids.map(prettifyId).join(', ');
	}

	async function confirm(): Promise<void> {
		deleting = true;
		const result = await api.deleteItem(itemId, deletionQuery(choices));
		deleting = false;
		if (result.data !== undefined) {
			ondeleted(result.data);
		} else {
			error = result.error ?? 'Failed to delete the item.';
		}
	}
</script>

<ModalDialog labelledby="delete-item-title" onclose={oncancel}>
	<div class="content">
		<p class="title" id="delete-item-title">Delete “{prettifyId(itemId)}”?</p>

		{#if error !== null}
			<p class="error" role="alert">{error}</p>
		{/if}

		{#if deletion === null}
			{#if error === null}<p class="muted">Reading what points at this item…</p>{/if}
		{:else}
			{#if rows.length === 0 && deletion.mentions.length === 0}
				<p class="muted">No other item points at it.</p>
			{/if}

			{#each rows as row (row.field)}
				{@const one = row.referrers.length === 1}
				<fieldset disabled={deleting}>
					<legend>
						{pluralize(row.referrers.length, 'item points', 'items point')} here through
						<code>{row.field}</code>:
						<span class="names">{names(row.referrers)}</span>
					</legend>
					<label>
						<input
							type="radio"
							name="cascade-{row.field}"
							checked={!row.cascaded}
							onchange={() => {
								choices = withCascade(choices, row.field, false);
							}}
						/>
						Keep {one ? 'it' : 'them'}
					</label>
					<label>
						<input
							type="radio"
							name="cascade-{row.field}"
							checked={row.cascaded}
							onchange={() => {
								choices = withCascade(choices, row.field, true);
							}}
						/>
						Delete {one ? 'it' : 'them'} too, and everything below
					</label>
				</fieldset>
			{/each}

			{#if rows.length > 0}
				<!-- Stays in place when every referrer is deleted along; there
				     is then nothing left to decide, and it says so. -->
				<fieldset disabled={deleting || !hasReferences(deletion)}>
					<legend>
						{#if hasReferences(deletion)}
							The items that are kept still point at what is deleted
						{:else}
							No kept item points at what is deleted
						{/if}
					</legend>
					<label>
						<input
							type="radio"
							name="references"
							checked={!choices.keepReferences}
							onchange={() => {
								choices = { ...choices, keepReferences: false };
							}}
						/>
						Remove those references
					</label>
					<label>
						<input
							type="radio"
							name="references"
							checked={choices.keepReferences}
							onchange={() => {
								choices = { ...choices, keepReferences: true };
							}}
						/>
						Leave them as broken links, which validation reports
					</label>
				</fieldset>
			{/if}

			{#if below.length > 0}
				<p class="along">
					Below them, also deleted ({below.length}): {names(below)}
				</p>
			{/if}

			{#if deletion.mentions.length > 0}
				<details>
					<summary>
						Mentioned in {pluralize(deletion.mentions.length, 'other place')}, which
						{deletion.mentions.length === 1 ? 'is' : 'are'} not changed
					</summary>
					<ul>
						{#each deletion.mentions as mention (`${mention.id}:${mention.path}:${String(mention.line)}`)}
							<li>
								<code>{mention.path}:{mention.line}</code>
								<span class="muted">{mentionPlace(mention.kind)}, names {mention.id}</span>
							</li>
						{/each}
					</ul>
				</details>
			{/if}

			{#if blocked !== null}
				<p class="error">{blocked}</p>
			{/if}
		{/if}

		<p class="muted">There is no undo here. A deleted file comes back only from version control.</p>

		<div class="actions">
			<button type="button" class="cancel" disabled={deleting} onclick={oncancel}>Cancel</button>
			<button
				type="button"
				class="confirm"
				disabled={deletion === null || blocked !== null || deleting}
				onclick={() => void confirm()}
			>
				{confirmLabel(deletion)}
			</button>
		</div>
	</div>
</ModalDialog>

<style>
	.content {
		padding: var(--space-4) var(--space-6);
		display: flex;
		flex-direction: column;
		gap: var(--space-3);
		max-height: calc(100vh - 2rem);
		overflow: auto;
	}

	.title {
		margin: 0;
		font-size: var(--text-base);
		font-weight: 600;
	}

	.muted {
		margin: 0;
		color: var(--color-fg-muted);
		font-size: var(--text-sm);
	}

	fieldset {
		display: flex;
		flex-direction: column;
		gap: var(--space-1);
		margin: 0;
		padding: var(--space-2) 0 0;
		border: 0;
		border-top: 1px solid var(--color-border);
		min-width: 0;
	}

	legend {
		float: left;
		width: 100%;
		padding: 0;
		margin-bottom: var(--space-1);
		font-size: var(--text-sm);
		font-weight: 600;
	}

	.names {
		font-weight: 400;
	}

	fieldset:disabled {
		color: var(--color-fg-muted);
	}

	fieldset:disabled label {
		cursor: default;
	}

	label {
		display: flex;
		align-items: baseline;
		gap: var(--space-2);
		font-size: var(--text-sm);
		cursor: pointer;
	}

	.along {
		margin: 0;
		font-size: var(--text-sm);
	}

	details {
		font-size: var(--text-sm);
	}

	summary {
		cursor: pointer;
		color: var(--color-fg-muted);
	}

	details ul {
		list-style: none;
		margin: var(--space-1) 0 0;
		padding: 0;
		max-height: 20vh;
		overflow: auto;
	}

	details li {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-2);
		padding: 0.1rem 0;
	}

	code {
		font-family: var(--font-mono);
		font-size: 0.9em;
	}

	.error {
		margin: 0;
		padding: var(--space-2) var(--space-3);
		font-size: var(--text-sm);
		color: var(--color-error-fg);
		background-color: var(--color-error-bg);
		border-radius: var(--radius-sm);
	}

	.actions {
		display: flex;
		justify-content: flex-end;
		gap: var(--space-3);
		margin-top: var(--space-2);
	}

	.cancel {
		background: none;
		border: none;
		padding: 0.35rem var(--space-2);
		color: var(--color-fg-muted);
		font-size: var(--text-sm);
		cursor: pointer;
	}

	.cancel:hover:enabled {
		color: var(--color-fg);
	}

	.confirm {
		background-color: var(--color-danger);
		color: var(--color-danger-fg);
		border: 1px solid var(--color-danger);
		border-radius: var(--radius-sm);
		padding: 0.35rem var(--space-4);
		font-size: var(--text-sm);
		font-weight: 600;
		cursor: pointer;
	}

	.confirm:disabled {
		opacity: 0.6;
		cursor: default;
	}
</style>
