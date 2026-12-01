<!--
  A view's quick filter in the head of its page: the field's name, then
  "All", one entry per value and "No value". One click switches the
  view to that value. Up to `CHIP_LIMIT` values the entries are chips;
  a longer list becomes a dropdown, which stays one row however many
  people a project has.

  The server decides what there is to pick and which pick the page was
  narrowed by (`QuickFilter`); this component only draws it and reports
  the click. What a pick does to the URL and to the browser's memory is
  the page's business (`viewPageQuery.ts`, `quickFilter.ts`).
-->
<script lang="ts">
	import type { QuickFilter } from '$lib/api/generated/QuickFilter';
	import type { QuickFilterPick } from '$lib/api/generated/QuickFilterPick';
	import { prettifyId } from './prettify';
	import { ALL, CHIP_LIMIT, NO_VALUE, samePick, valuePick } from './quickFilter';

	interface Props {
		quickFilter: QuickFilter;
		onpick: (pick: QuickFilterPick) => void;
	}

	let { quickFilter, onpick }: Props = $props();

	interface Entry {
		pick: QuickFilterPick;
		label: string;
	}

	const entries = $derived<Entry[]>([
		{ pick: ALL, label: 'All' },
		...quickFilter.options.map((option) => ({
			pick: valuePick(option.value),
			label: option.label
		})),
		{ pick: NO_VALUE, label: 'No value' }
	]);

	const pickedIndex = $derived(
		entries.findIndex((entry) => samePick(entry.pick, quickFilter.picked))
	);
	const asChips = $derived(quickFilter.options.length <= CHIP_LIMIT);
	// Read like a column header: `depends_on` as "Depends On".
	const fieldLabel = $derived(prettifyId(quickFilter.field));
</script>

<div class="quick-filter" role="group" aria-label="Quick filter by {fieldLabel}">
	<span class="field">{fieldLabel}</span>
	{#if asChips}
		<div class="chips">
			{#each entries as entry, index (index)}
				<button
					type="button"
					class="chip"
					class:picked={index === pickedIndex}
					aria-pressed={index === pickedIndex}
					onclick={() => {
						onpick(entry.pick);
					}}
				>
					{entry.label}
				</button>
			{/each}
		</div>
	{:else}
		<select
			aria-label="Quick filter by {fieldLabel}"
			value={pickedIndex}
			onchange={(event) => {
				const entry = entries[Number(event.currentTarget.value)];
				if (entry !== undefined) onpick(entry.pick);
			}}
		>
			{#each entries as entry, index (index)}
				<option value={index}>{entry.label}</option>
			{/each}
		</select>
	{/if}
</div>

<style>
	.quick-filter {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-1) var(--space-3);
		min-width: 0;
		font-size: var(--text-sm);
	}

	.field {
		flex-shrink: 0;
		color: var(--color-fg-muted);
	}

	.chips {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-1);
		min-width: 0;
	}

	.chip {
		background-color: var(--color-bg);
		color: var(--color-fg);
		border: 1px solid var(--color-border);
		border-radius: var(--radius-full);
		padding: 0.15rem var(--space-3);
		font-size: var(--text-sm);
		cursor: pointer;
		max-width: 16rem;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.chip:hover {
		border-color: var(--color-accent);
	}

	.chip.picked {
		background-color: var(--color-accent);
		border-color: var(--color-accent);
		color: var(--color-accent-fg);
		font-weight: 600;
	}

	select {
		background-color: var(--color-bg);
		color: var(--color-fg);
		border: 1px solid var(--color-border);
		border-radius: var(--radius-sm);
		padding: 0.25rem var(--space-2);
		font-size: var(--text-sm);
		max-width: 20rem;
	}
</style>
